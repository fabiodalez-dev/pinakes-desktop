//! What makes a large library comfortable: light covers, a choice of everything found, an import that says what it changes.
mod common;
use common::*;
use pinakes_core::{Reply, Req};
use serde_json::{json, Value};

fn photo(w: u32, h: u32, as_: image::ImageFormat) -> Vec<u8> {
    // noise: a picture that does not shrink to nothing
    let mut n = 7u32;
    let i = image::RgbaImage::from_fn(w, h, |x, _| { n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345); image::Rgba([(n >> 16) as u8, (n >> 20) as u8, 90, if x < 10 { 0 } else { 255 }]) });
    let i = image::DynamicImage::ImageRgba8(i);
    let i = if as_ == image::ImageFormat::Jpeg { i.to_rgb8().into() } else { i };
    let mut out = std::io::Cursor::new(vec![]);
    i.write_to(&mut out, as_).unwrap();
    out.into_inner()
}
fn cover(l: &Lib, at: &str) -> (String, Vec<u8>) {
    match l.0.handle(Req::new("GET", at, vec![])) { Reply::File { mime, bytes, .. } => (mime, bytes), Reply::Json(s, v) => panic!("{at}: {s} {v}"), Reply::Disk { .. } => panic!("{at}") }
}

#[test]
fn a_heavy_cover_has_a_light_one_that_goes_with_it() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Con copertina" }));
    let minis = || std::fs::read_dir(l.1.join("copertine/mini")).map(|d| d.count()).unwrap_or(0);
    for kind in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
        let big = photo(900, 1200, kind);
        assert_eq!(l.send(&format!("/api/books/{id}/cover"), &big).0, 200);
        let v = l.get(&format!("/api/books/{id}"))["copertina"].as_str().unwrap().to_string();
        assert_eq!(cover(&l, &format!("/api/covers/{id}?v={v}")).1, big, "the original is never touched");
        for _ in 0..2 {
            let (mime, small) = cover(&l, &format!("/api/covers/{id}?v={v}&mini=1"));
            let i = image::load_from_memory(&small).unwrap().to_rgb8();
            assert!(mime == "image/jpeg" && (i.width(), i.height()) == (480, 640) && small.len() < big.len() / 2);
            if kind == image::ImageFormat::Png { assert!(i.get_pixel(1, 300).0.iter().all(|c| *c > 235), "what is transparent is white"); }
        }
        assert_eq!(minis(), 1, "one for each picture, and the old one left with its picture");
    }
    // a light picture is served as it is, and so is one that cannot be read
    let light = photo(120, 160, image::ImageFormat::Jpeg);
    l.send(&format!("/api/books/{id}/cover"), &light);
    assert_eq!(cover(&l, &format!("/api/covers/{id}?mini=1")).1, light);
    let mut broken = vec![0xff, 0xd8, 0xff];
    broken.resize(100 * 1024, 1);
    l.send(&format!("/api/books/{id}/cover"), &broken);
    assert_eq!(cover(&l, &format!("/api/covers/{id}?mini=1")).1, broken);
    assert_eq!(minis(), 0);
}

#[test]
fn a_cover_does_not_wait_for_the_library() {
    let l = lib();
    let (id, other) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    let big = photo(900, 1200, image::ImageFormat::Jpeg);
    l.send(&format!("/api/books/{id}/cover"), &big);
    let v = l.get(&format!("/api/books/{id}"))["copertina"].as_str().unwrap().to_string();
    // somebody holds the library, as a long import does
    let held = l.0.db();
    std::thread::scope(|s| {
        let t = s.spawn(|| cover(&l, &format!("/api/covers/{id}?v={v}&mini=1")).1.len());
        let from = std::time::Instant::now();
        while !t.is_finished() && from.elapsed().as_secs() < 20 { std::thread::sleep(std::time::Duration::from_millis(5)); }
        let done = t.is_finished();
        drop(held);
        assert!(done && t.join().unwrap() > 0);
    });
    // the name is only believed for its own item, and never leads out of the folder
    for bad in [format!("/api/covers/{other}?v={v}"), format!("/api/covers/{other}?v={other}-/../../biblioteca.db"), format!("/api/covers/{other}?v=../biblioteca.db")] {
        assert_eq!(l.no("GET", &bad, Value::Null).0, 404, "{bad}");
    }
}

#[test]
fn everything_a_search_finds_can_be_chosen() {
    let l = lib();
    let mine: Vec<i64> = (0..70).map(|i| l.book(json!({ "titolo": format!("Cercato {i}"), "tipo_media": if i % 2 == 0 { "libro" } else { "disco" } }))).collect();
    l.book(json!({ "titolo": "Un altro" }));
    let gone = l.book(json!({ "titolo": "Cercato e buttato" }));
    l.del(&format!("/api/books/{gone}"));
    assert_eq!(l.get("/api/books/ids?q=cercato")["ids"], json!(mine));
    assert_eq!(l.get("/api/books/ids?q=cercato&media=disco")["ids"].as_array().unwrap().len(), 35);
}

#[test]
fn a_preview_says_what_would_change() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Vecchio titolo", "isbn13": "9780306406157", "autori": [{ "nome": "Rossi Mario" }], "editori": ["Prima"], "numero_pagine": 100, "descrizione": "Resta" }));
    l.book(json!({ "titolo": "Uguale", "isbn13": "9788807900389", "autori": [{ "nome": "Bianchi Anna" }] }));
    let f = "isbn13;titolo;autori;editore;numero_pagine;descrizione\n9780306406157;Nuovo titolo;Mario Rossi;Seconda;100;\n9788807900389;Uguale;Bianchi Anna;;;\n;Mai visto;Verdi;Terza;5;\n";
    let v = l.send("/api/import", f.as_bytes()).1;
    assert_eq!((&v["nuovi"], &v["aggiornati"], &v["cambi"]), (&json!(1), &json!(2), &json!({ "editore": 1, "titolo": 1 })), "{v}");
    // and it was only a preview
    assert_eq!(l.get(&format!("/api/books/{id}"))["titolo"], "Vecchio titolo");
}
