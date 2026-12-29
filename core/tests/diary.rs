//! Readings, notes, photographs and what is written about a loan.
mod common;
use common::*;
use image::ImageEncoder;
use serde_json::{json, Value};

fn diary(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}/diary")) }
/// The readings, from the last: start, end.
fn times(l: &Lib, id: i64) -> Vec<(String, String)> {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    diary(l, id)["letture"].as_array().unwrap().iter().map(|x| (s(&x["inizio"]), s(&x["fine"]))).collect()
}
fn pair(a: &str, b: &str) -> (String, String) { (a.into(), b.into()) }
fn at(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}")) }

/// A picture of two colours, wide and low, as a camera writes it: turned, with a place in it.
fn camera(w: u32, h: u32) -> Vec<u8> {
    let i = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([250, 0, 0]) } else { image::Rgb([0, 0, 250]) });
    let mut j = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 90).encode_image(&i).unwrap();
    // orientation 6: held upright, to be turned a quarter to the right
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
    exif.extend(b"GPS-CASA-MIA");
    let mut out = j[..2].to_vec();
    out.extend([0xff, 0xe1]);
    out.extend(((exif.len() + 2) as u16).to_be_bytes());
    out.extend(&exif);
    out.extend(&j[2..]);
    out
}

#[test]
fn a_book_read_twice_counts_in_both_years() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Riletto", "numero_pagine": 100, "stato_lettura": "letto", "date_started": "2023-12-01", "date_read": "2024-01-10", "rating": 3 }));
    assert_eq!(times(&l, id), [pair("2023-12-01", "2024-01-10")]);
    // begun again: the first time stays as it was
    let b = l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "in_lettura" }));
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert!(b["date_started"] == today && b["date_read"].is_null() && b["rating"] == 3, "{b}");
    assert_eq!(times(&l, id), [pair(&today, ""), pair("2023-12-01", "2024-01-10")]);
    l.put(&format!("/api/books/{id}"), json!({ "date_started": "2025-03-01" }));
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "letto", "date_read": "2025-04-02", "rating": 5 }));
    assert_eq!(times(&l, id), [pair("2025-03-01", "2025-04-02"), pair("2023-12-01", "2024-01-10")]);
    let d = diary(&l, id);
    assert_eq!((&d["letture"][0]["voto"], &d["letture"][1]["voto"]), (&json!(5), &json!(3)), "each time has its vote");
    let s = l.get("/api/stats?anno=2024");
    assert_eq!(s["letti_anno"], json!([{ "anno": "2024", "n": 1 }, { "anno": "2025", "n": 1 }]));
    assert_eq!(s["letti_mese"], json!([{ "mese": "01", "n": 1, "pagine": 100 }]));
    assert_eq!(s["diario"][0]["titolo"], "Riletto");
    // saving the page again changes nothing
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "letto", "date_started": "2025-03-01", "date_read": "2025-04-02", "rating": 5, "titolo": "Riletto!" }));
    assert_eq!(times(&l, id).len(), 2);
}

#[test]
fn a_reading_begun_by_mistake_leaves_no_trace() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Per sbaglio" }));
    assert!(times(&l, id).is_empty());
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "in_lettura" }));
    assert_eq!(times(&l, id).len(), 1);
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "da_leggere" }));
    assert!(times(&l, id).is_empty());
    // read, nobody knows when
    let b = l.book(json!({ "titolo": "Da ragazzo", "stato_lettura": "letto" }));
    assert!(times(&l, b).is_empty() && at(&l, b)["stato_lettura"] == "letto");
    // left halfway is not read
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "abbandonato", "date_started": "2025-01-01", "date_read": "2025-01-05" }));
    assert_eq!((diary(&l, id)["letture"][0]["abbandonata"].as_i64(), l.get("/api/stats?anno=2025")["letti_mese"].clone()), (Some(1), json!([])));
}

#[test]
fn the_diary_is_written_by_hand_and_the_item_follows() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Diario" }));
    let at_ = format!("/api/books/{id}/readings");
    let old = l.post(&at_, json!({ "inizio": "2010-05-01", "fine": "2010-06-01", "voto": 4, "nota": "in treno" }))["id"].clone();
    let b = at(&l, id);
    assert!(b["stato_lettura"] == "letto" && b["date_read"] == "2010-06-01" && b["rating"] == 4, "{b}");
    let open = l.post(&at_, json!({ "inizio": "2025-05-01" }))["id"].clone();
    assert_eq!(at(&l, id)["stato_lettura"], "in_lettura");
    assert_eq!(l.no("POST", &at_, json!({ "inizio": "2025-06-01" })).0, 422, "one at a time");
    // an older one, remembered later, does not become the present one
    l.post(&at_, json!({ "fine": "1999-01-01" }));
    assert_eq!(at(&l, id)["date_started"], "2025-05-01");
    l.put(&format!("/api/readings/{open}"), json!({ "fine": "2025-05-20", "voto": 2 }));
    let b = at(&l, id);
    assert!(b["stato_lettura"] == "letto" && b["date_started"] == "2025-05-01" && b["date_read"] == "2025-05-20" && b["rating"] == 2, "what was not named stays: {b}");
    for x in [json!({}), json!({ "inizio": "2025-02-30" }), json!({ "inizio": "2025-02-02", "fine": "2025-02-01" }), json!({ "fine": "2025-02-02", "voto": 6 })] { assert_eq!(l.no("POST", &at_, x).0, 422); }
    l.del(&format!("/api/readings/{open}"));
    assert_eq!((at(&l, id)["date_read"].as_str(), diary(&l, id)["letture"][0]["nota"].as_str()), (Some("2010-06-01"), Some("in treno")));
    for x in diary(&l, id)["letture"].as_array().unwrap().clone() { l.del(&format!("/api/readings/{}", x["id"])); }
    assert!(at(&l, id)["date_read"].is_null());
    assert_eq!(l.no("DELETE", &format!("/api/readings/{old}"), Value::Null).0, 404);
    let wish = l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
    assert_eq!(l.no("POST", &format!("/api/books/{wish}/readings"), json!({ "fine": "2025-01-01" })).0, 409);
}

#[test]
fn what_was_put_in_already_begun_goes_on_while_other_times_are_remembered() {
    let l = lib();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    // nobody said when it was begun: the diary has nothing for the reading that goes on
    let id = l.book(json!({ "titolo": "Già iniziato", "stato_lettura": "in_lettura" }));
    let at_ = format!("/api/books/{id}/readings");
    assert!(times(&l, id).is_empty());
    l.post(&at_, json!({ "inizio": "2010-05-01", "fine": "2010-06-01", "voto": 4 }));
    assert_eq!(at(&l, id)["stato_lettura"], "in_lettura", "what ended before it was put in is another time");
    let left = l.post(&at_, json!({ "inizio": "2015-01-01", "abbandonata": 1 }))["id"].clone();
    assert_eq!(at(&l, id)["stato_lettura"], "in_lettura");
    l.del(&format!("/api/readings/{left}"));
    assert_eq!(at(&l, id)["stato_lettura"], "in_lettura");
    // finished today: one more time in the diary, and the old one as it was written
    let b = l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "letto" }));
    assert!(b["stato_lettura"] == "letto" && b["date_read"] == today, "{b}");
    assert_eq!(times(&l, id), [pair("", &today), pair("2010-05-01", "2010-06-01")]);
    // written by hand with a day from when it is here: it is the one that was going on, and it has ended
    let id = l.book(json!({ "titolo": "Finito oggi", "stato_lettura": "in_lettura" }));
    l.post(&format!("/api/books/{id}/readings"), json!({ "fine": today }));
    assert_eq!(at(&l, id)["stato_lettura"], "letto");
    // the other record of the same item brings its old time and ends nothing
    let (a, b) = (l.book(json!({ "titolo": "Doppio", "stato_lettura": "in_lettura" })), l.book(json!({ "titolo": "Doppio", "stato_lettura": "letto", "date_started": "2012-03-01", "date_read": "2012-04-01" })));
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!((at(&l, a)["stato_lettura"].clone(), times(&l, a)), (json!("in_lettura"), vec![pair("2012-03-01", "2012-04-01")]));
    // one that is being read too says when this was begun
    let (a, b) = (l.book(json!({ "titolo": "In corso", "stato_lettura": "in_lettura" })), l.book(json!({ "titolo": "In corso", "stato_lettura": "in_lettura", "date_started": "2025-02-01", "rating": 4 })));
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!((at(&l, a)["date_started"].clone(), times(&l, a)), (json!("2025-02-01"), vec![pair("2025-02-01", "")]));
}

#[test]
fn notes_and_quotations() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Con appunti" }));
    let to = format!("/api/books/{id}/notes");
    let n = l.post(&to, json!({ "testo": "  La prima cosa\nbella  ", "pagina": "12", "quando": "2025-01-01", "citazione": 1 }))["id"].clone();
    l.post(&to, json!({ "testo": "Un pensiero <b>mio</b>" }));
    let v = diary(&l, id)["appunti"].clone();
    assert!(v.as_array().unwrap().len() == 2 && v[1]["testo"] == "La prima cosa\nbella" && v[1]["citazione"] == 1 && v[0]["testo"] == "Un pensiero <b>mio</b>", "{v}");
    l.put(&format!("/api/notes/{n}"), json!({ "pagina": "13" }));
    let v = diary(&l, id)["appunti"][1].clone();
    assert!(v["pagina"] == "13" && v["citazione"] == 1 && v["quando"] == "2025-01-01", "{v}");
    assert_eq!(l.no("POST", &to, json!({ "testo": "   " })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/notes/{n}"), json!({ "testo": "" })).0, 422);
    l.del(&format!("/api/notes/{n}"));
    assert_eq!(diary(&l, id)["appunti"].as_array().unwrap().len(), 1);
    assert_eq!(l.no("POST", "/api/books/999/notes", json!({ "testo": "x" })).0, 404);
}

#[test]
fn a_photograph_is_turned_made_lighter_and_says_nothing_of_the_place() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Con foto" }));
    let (s, f) = l.send(&format!("/api/books/{id}/photos?didascalia=La+dedica"), &camera(3000, 1000));
    assert_eq!(s, 201, "{f}");
    let name = f["file"].as_str().unwrap();
    let kept = l.file(&format!("/api/covers/f{id}?v={name}"));
    assert!(!kept.windows(8).any(|w| w == b"GPS-CASA") && !kept.windows(4).any(|w| w == b"Exif"));
    let i = image::load_from_memory(&kept).unwrap().to_rgb8();
    assert_eq!(i.dimensions(), (800, 2400));
    assert!(i.get_pixel(400, 100)[0] > 200 && i.get_pixel(400, 2300)[2] > 200, "red stood on the left: turned, it is on top");
    assert!(l.file(&format!("/api/covers/f{id}?v={name}&mini=1")).len() <= kept.len());
    assert_eq!(l.send(&format!("/api/books/{id}/photos"), b"non sono una foto").0, 422);
    assert_eq!(l.send("/api/books/999/photos", PNG).0, 404);
    // it becomes the cover, and the two live apart
    l.post(&format!("/api/photos/{}/cover", f["id"]), json!({}));
    l.del(&format!("/api/photos/{}", f["id"]));
    assert!(diary(&l, id)["foto"].as_array().unwrap().is_empty());
    assert!(!l.1.join("copertine").join(name).exists());
    assert_eq!(l.file(&format!("/api/covers/{id}")).len(), kept.len());
}

#[test]
fn photographs_and_diary_come_back_with_a_backup_and_go_with_the_item() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Salvato", "stato_lettura": "letto", "date_read": "2025-01-01" }));
    l.post(&format!("/api/books/{id}/notes"), json!({ "testo": "Resta" }));
    let f = l.send(&format!("/api/books/{id}/photos"), PNG).1;
    let name = f["file"].as_str().unwrap().to_string();
    let zip = l.file("/api/backup");
    let m = lib();
    assert_eq!(m.send("/api/restore", &zip).0, 200);
    let d = diary(&m, id);
    assert!(d["foto"][0]["file"] == name.as_str() && d["appunti"][0]["testo"] == "Resta" && d["letture"][0]["fine"] == "2025-01-01", "{d}");
    assert!(m.1.join("copertine").join(&name).is_file());
    // thrown away for good, its photographs go too, but not while a copy still has them
    l.del(&format!("/api/books/{id}"));
    l.del("/api/trash");
    assert!(l.1.join("copertine").join(&name).exists(), "the copy made just before still shows it");
}

#[test]
fn a_loan_says_how_the_item_left_and_how_it_came_back() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Prestato bene" }));
    let other = l.book(json!({ "titolo": "Un altro" }));
    let x = l.post("/api/loans", json!({ "libro_id": id, "persona": "Marta", "data_prestito": "2025-01-01", "data_scadenza": "2025-02-01", "stato_uscita": "Come nuovo", "note": "per la tesi" }))["id"].clone();
    let one = || l.get(&format!("/api/loans?libro={id}"))["items"][0].clone();
    assert_eq!(l.send(&format!("/api/books/{id}/photos?prestito={x}&momento=uscita"), PNG).0, 201);
    assert_eq!(l.send(&format!("/api/books/{other}/photos?prestito={x}"), PNG).0, 404, "the loan is of another item");
    assert!(one()["foto"] == 1 && one()["stato_uscita"] == "Come nuovo");
    // everything about an open loan can be put right
    l.put(&format!("/api/loans/{x}"), json!({ "persona": "Marta Rossi", "data_prestito": "2025-01-03", "data_scadenza": "2025-03-01" }));
    assert!(one()["persona"] == "Marta Rossi" && one()["note"] == "per la tesi");
    for b in [json!({ "persona": " " }), json!({ "data_prestito": "2025-05-01" }), json!({ "data_prestito": "" }), json!({ "data_scadenza": "domani" })] { assert_eq!(l.no("PUT", &format!("/api/loans/{x}"), b).0, 422); }
    l.post(&format!("/api/loans/{x}/return"), json!({ "data": "2025-02-20", "stato_rientro": "Costa piegata", "nota_rientro": "ne parliamo" }));
    assert!(one()["stato_rientro"] == "Costa piegata" && one()["data_restituzione"] == "2025-02-20");
    // closed: its story stays, what is written about it may change
    assert_eq!(l.no("PUT", &format!("/api/loans/{x}"), json!({ "persona": "Ugo" })).0, 409);
    l.put(&format!("/api/loans/{x}"), json!({ "nota_rientro": "chiarito", "persona": "Marta Rossi" }));
    assert_eq!(one()["nota_rientro"], "chiarito");
    for (q, n) in [("marta", 1), ("prestato", 1), ("TESI", 1), ("nessuno", 0), ("%25", 0)] { assert_eq!(l.get(&format!("/api/loans?q={q}"))["items"].as_array().unwrap().len(), n, "{q}"); }
    // the photograph outlives the loan
    l.del(&format!("/api/loans/{x}"));
    assert!(diary(&l, id)["foto"][0]["prestito_id"].is_null());
    l.put(&format!("/api/books/{id}"), json!({ "non_prestare": 1 }));
    assert_eq!(l.no("POST", "/api/loans", json!({ "libro_id": id, "persona": "Ugo" })).0, 409);
}

#[test]
fn the_new_fields_go_out_and_come_back() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Firmato", "proprietario": "Lia", "firmata": 1, "dedica": "A Lia, l’autore", "non_prestare": 1, "condition_lt": "Buone", "date_started": "2025-01-01", "date_read": "2025-01-09", "stato_lettura": "letto" }));
    let m = lib();
    assert_eq!(m.send("/api/import?esegui=1", &l.file("/api/export?formato=completo")).0, 200);
    let (a, b) = (at(&l, id), m.get(&format!("/api/books/{}", m.get("/api/books")["items"][0]["id"])));
    for k in ["proprietario", "firmata", "dedica", "non_prestare", "condition_lt", "date_started", "date_read"] { assert_eq!(a[k], b[k], "{k}"); }
}

#[test]
fn a_goal_for_the_year() {
    let l = lib();
    assert!(l.get("/api/stats?anno=2026")["obiettivo"].is_null());
    l.put("/api/goal/2026", json!({ "n": 24 }));
    assert_eq!((&l.get("/api/stats?anno=2026")["obiettivo"], &l.get("/api/stats?anno=2025")["obiettivo"]), (&json!(24), &Value::Null));
    l.put("/api/goal/2026", json!({ "n": 0 }));
    assert!(l.get("/api/stats?anno=2026")["obiettivo"].is_null());
}

#[test]
fn a_merge_keeps_both_diaries() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Doppio", "stato_lettura": "letto", "date_read": "2020-01-01" }));
    let b = l.book(json!({ "titolo": "Doppio", "stato_lettura": "letto", "date_started": "2024-01-01", "date_read": "2024-02-01" }));
    l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "sua" }));
    l.send(&format!("/api/books/{b}/photos"), PNG);
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    let d = diary(&l, a);
    assert_eq!((d["letture"].as_array().unwrap().len(), d["appunti"].as_array().unwrap().len(), d["foto"].as_array().unwrap().len()), (2, 1, 1));
    assert_eq!(at(&l, a)["date_read"], "2024-02-01", "the item shows the last time");
    let c = l.book(json!({ "titolo": "Vuoto" }));
    let e = l.book(json!({ "titolo": "Vuoto", "stato_lettura": "letto", "date_read": "2021-01-01" }));
    l.post("/api/books/merge", json!({ "tieni": c, "altri": [e] }));
    assert_eq!(times(&l, c), [pair("", "2021-01-01")], "the same time is not written twice");
}

#[test]
fn a_picture_that_unfolds_beyond_the_memory_is_refused() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Bomba" }));
    // 300 MB of black in a small file
    let mut png = vec![];
    image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::NoFilter)
        .write_image(&vec![0; 10_000 * 10_000 * 3], 10_000, 10_000, image::ExtendedColorType::Rgb8).unwrap();
    assert!(png.len() < 5_000_000, "{}", png.len());
    assert_eq!(l.send(&format!("/api/books/{id}/photos"), &png).0, 422);
}

/// All that a change of state touches: the item, its diary, the lists of who reads.
fn standing(l: &Lib, id: i64) -> Value {
    let (b, lists) = (l.get(&format!("/api/books/{id}")), l.get("/api/browse"));
    let mut rows = l.get(&format!("/api/books/{id}/diary"))["letture"].clone();
    // a reading that vanished comes back as a new row
    for r in rows.as_array_mut().unwrap() { r.as_object_mut().unwrap().remove("id"); }
    let ids = |k: &str| lists[k].as_array().unwrap().iter().map(|x| x["id"].clone()).collect::<Vec<_>>();
    json!([b["stato_lettura"], b["date_started"], b["date_read"], b["pagina_corrente"], b["rating"], rows, ids("queue"), ids("paused")])
}

#[test]
fn a_state_chosen_with_one_button_is_taken_back_with_all_it_wrote() {
    let l = lib();
    let other = l.book(json!({ "titolo": "Un altro in coda" }));
    let from = [
        json!({ "titolo": "Mai aperto" }), json!({ "titolo": "Letto, non si sa quando", "stato_lettura": "letto" }),
        json!({ "titolo": "Letto nel 2024", "stato_lettura": "letto", "date_started": "2024-01-01", "date_read": "2024-02-01", "rating": 4 }),
        json!({ "titolo": "A metà", "stato_lettura": "in_lettura", "date_started": "2024-05-01", "pagina_corrente": 40, "numero_pagine": 200 }),
        json!({ "titolo": "Lasciato", "stato_lettura": "abbandonato", "date_started": "2024-05-01" }),
    ];
    for b in from { for to in ["da_leggere", "in_lettura", "letto", "abbandonato"] {
        let id = l.book(b.clone()); let at = format!("/api/books/{id}/state");
        let list = match b["stato_lettura"].as_str() { None => Some("add"), Some("in_lettura") => Some("pause"), _ => None };
        if let Some(a) = list { l.put("/api/browse", json!({ "action": a, "id": id })); }
        if list == Some("add") { l.put("/api/browse", json!({ "action": "add", "id": other })); }
        let was = standing(&l, id);
        let back = l.post(&at, json!({ "stato_lettura": to }))["annulla"].clone();
        assert_eq!(l.get(&format!("/api/books/{id}"))["stato_lettura"], to);
        l.put(&at, back);
        assert_eq!(standing(&l, id), was, "{} → {to}", b["titolo"]);
        if list == Some("add") { l.put("/api/browse", json!({ "action": "remove", "id": other })); l.put("/api/browse", json!({ "action": "remove", "id": id })); }
    } }
}

#[test]
fn what_came_after_a_change_of_state_is_not_thrown_away() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Dune" })); let at = format!("/api/books/{id}/state"); let diary = format!("/api/books/{id}/diary");
    let back = l.post(&at, json!({ "stato_lettura": "letto" }))["annulla"].clone();
    // something was written about the reading that began with the button
    let r = l.get(&diary)["letture"][0]["id"].clone();
    l.put(&format!("/api/readings/{r}"), json!({ "nota": "In treno" }));
    assert_eq!(l.no("PUT", &at, back).0, 409);
    assert!(l.get(&diary)["letture"][0]["nota"] == "In treno" && l.get(&format!("/api/books/{id}"))["stato_lettura"] == "letto");
    // or the state is already another
    let b = l.book(json!({ "titolo": "Emma" })); let at = format!("/api/books/{b}/state");
    let back = l.post(&at, json!({ "stato_lettura": "in_lettura" }))["annulla"].clone();
    l.put(&format!("/api/books/{b}"), json!({ "stato_lettura": "letto" }));
    let was = standing(&l, b);
    assert_eq!(l.no("PUT", &at, back).0, 409);
    assert_eq!(standing(&l, b), was);
    // a state that is not one, an item that is not there
    for x in [json!({}), json!({ "stato_lettura": "altro" }), json!({ "stato_lettura": 3 })] { assert_eq!(l.no("POST", &at, x).0, 422); }
    assert_eq!(l.no("POST", "/api/books/999/state", json!({ "stato_lettura": "letto" })).0, 404);
}

#[test]
fn taking_back_a_state_touches_only_the_readings_of_that_item_and_that_person() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Dune", "stato_lettura": "letto", "date_started": "2024-01-01", "date_read": "2024-02-01" }));
    let other = l.book(json!({ "titolo": "Emma", "stato_lettura": "letto", "date_started": "2023-01-01", "date_read": "2023-02-01" }));
    let of = |b: i64| l.get(&format!("/api/books/{b}/diary"))["letture"].clone();
    let (mine, theirs) = (of(id), of(other));
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    l.put("/api/readers/now", json!({ "id": anna }));
    let at = format!("/api/books/{id}/state");
    let mut back = l.post(&at, json!({ "stato_lettura": "in_lettura" }))["annulla"].clone();
    for r in [&mine[0]["id"], &theirs[0]["id"]] {
        back["nuove"] = json!([r]);
        assert_eq!(l.no("PUT", &at, back.clone()).0, 409);
    }
    l.put("/api/readers/now", json!({ "id": null }));
    assert!(of(id) == mine && of(other) == theirs);
}
