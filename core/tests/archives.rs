//! The archives as the page uses them: a tree of units, who stands around it, files, and what a copy brings back.
use pinakes_core::{App, Reply, Req};
use serde_json::{json, Value};

struct Lib { app: App, dir: tempfile::TempDir }
impl Lib {
    fn new() -> Lib { let dir = tempfile::tempdir().unwrap(); Lib { app: App::open(dir.path()).unwrap(), dir } }
    fn raw(&self, m: &str, p: &str, b: Vec<u8>) -> (u16, Value) {
        match self.app.handle(Req::new(m, &format!("/api{p}"), b)) { Reply::Json(s, v) => (s, v), Reply::File { name, mime, bytes } => (200, json!({ "name": name, "mime": mime, "n": bytes.len() })), Reply::Disk { .. } => panic!("{p}") }
    }
    fn go(&self, m: &str, p: &str, b: Value) -> (u16, Value) { self.raw(m, p, b.to_string().into_bytes()) }
    fn get(&self, p: &str) -> Value { let (s, v) = self.raw("GET", p, vec![]); assert_eq!(s, 200, "{p}: {v}"); v }
    fn make(&self, k: &str, b: Value) -> i64 { let (s, v) = self.go("POST", &format!("/archives/{k}"), b); assert_eq!(s, 201, "{v}"); v["id"].as_i64().unwrap() }
    fn unit(&self, code: &str, level: &str, up: Option<i64>) -> i64 { self.make("units", json!({ "reference_code": code, "level": level, "constructed_title": format!("Titolo {code}"), "parent_id": up })) }
}
fn png() -> Vec<u8> {
    let mut v = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(4, 4, image::Rgb([9, 9, 9])).write_to(&mut v, image::ImageFormat::Png).unwrap();
    v.into_inner()
}

#[test]
fn the_tree_opens_a_level_at_a_time_and_goes_with_its_top() {
    let l = Lib::new();
    let f = l.unit("F1", "fonds", None);
    let s = l.unit("F1.1", "series", Some(f));
    let x = l.unit("F1.1.1", "file", Some(s));
    let top = l.get("/archives/units");
    assert_eq!((top["total"].as_i64(), top["items"][0]["dentro"].as_i64()), (Some(1), Some(1)));
    assert_eq!(l.get(&format!("/archives/units?dentro={s}"))["items"][0]["id"], x);
    let g = l.get(&format!("/archives/units/{x}"));
    assert_eq!(g["sopra"].as_array().unwrap().iter().map(|v| v["id"].as_i64().unwrap()).collect::<Vec<_>>(), [f, s]);
    // no unit stands under itself, near or far
    for p in [f, x] { assert_eq!(l.go("PUT", &format!("/archives/units/{f}"), json!({ "parent_id": p })).0, 422); }
    assert_eq!(l.get(&format!("/archives/units/{f}/under"))["n"], 2);
    assert_eq!(l.go("DELETE", &format!("/archives/units/{f}"), json!({})).0, 200);
    assert_eq!(l.get("/archives/units?tutti=1")["total"], 0);
}

#[test]
fn a_code_is_one_and_the_years_go_forward() {
    let l = Lib::new();
    let a = l.unit("A", "fonds", None);
    assert_eq!(l.go("POST", "/archives/units", json!({ "reference_code": "a", "level": "fonds", "constructed_title": "x" })).0, 409);
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "date_start": 1950, "date_end": 1940 })).0, 422);
    // the other year is the one already written
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "date_start": -44 })).0, 200);
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "date_end": -50 })).0, 422);
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "iiif_manifest_url": "javascript:alert(1)" })).0, 422);
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "ark_identifier": "https://n2t.net/ark:/12345/x" })).0, 200);
    assert_eq!(l.get(&format!("/archives/units/{a}"))["ark_identifier"], "ark:/12345/x");
    let b = l.unit("B", "fonds", None);
    assert_eq!(l.go("PUT", &format!("/archives/units/{b}"), json!({ "ark_identifier": "ark:/12345/x" })).0, 409);
    for m in [json!({ "level": "" }), json!({ "level": "cassa" }), json!({ "constructed_title": " " }), json!({ "reference_code": "" })] { assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), m).0, 422); }
    // an emptied field goes back to what it is when nothing is said
    assert_eq!(l.go("PUT", &format!("/archives/units/{a}"), json!({ "specific_material": "", "institution_code": "", "material_status": "" })).0, 200);
}

#[test]
fn search_reads_accents_words_and_quotes() {
    let l = Lib::new();
    let f = l.unit("F", "fonds", None);
    let x = l.make("units", json!({ "reference_code": "F.1", "level": "file", "constructed_title": "Lettere dalla Città", "parent_id": f, "date_start": 1912 }));
    for q in ["citta", "lettere%201912", "%22citt%C3%A0%22"] {
        let v = l.get(&format!("/archives/units?q={q}"));
        assert_eq!(v["items"][0]["id"], x, "{q}");
        assert_eq!(v["items"][0]["sopra"][0]["id"], f);
    }
    assert_eq!(l.get("/archives/units?q=%22citta%22")["total"], 0);
    assert_eq!(l.get("/archives/units?livello=file")["total"], 1);
}

#[test]
fn what_is_kept_back_hides_all_that_is_under_it() {
    let l = Lib::new();
    let f = l.unit("F", "fonds", None);
    let s = l.unit("F.1", "series", Some(f));
    let x = l.unit("F.1.1", "file", Some(s));
    l.make("units", json!({ "reference_code": "G", "level": "fonds", "constructed_title": "Aperto" }));
    let who = l.make("agents", json!({ "type": "person", "authorised_form": "Rossi, Maria" }));
    l.go("PUT", &format!("/archives/units/{x}"), json!({ "soggetti": [{ "id": who, "role": "creator" }] }));
    l.go("PUT", &format!("/archives/units/{s}"), json!({ "published": 0 }));
    assert_eq!(l.get("/archives/units?tutti=1&pubblici=1")["total"], 2);
    assert_eq!(l.raw("GET", &format!("/archives/units/{x}?pubblici=1"), vec![]).0, 404);
    assert_eq!(l.get(&format!("/archives/units/{f}?pubblici=1"))["figli"], json!([]));
    // who is only in papers kept back is kept back too
    assert_eq!(l.raw("GET", &format!("/archives/agents/{who}?pubblici=1"), vec![]).0, 404);
    assert_eq!(l.get(&format!("/archives/agents/{who}"))["unita"][0]["id"], x);
}

#[test]
fn people_activities_and_places_stand_around_a_unit() {
    let l = Lib::new();
    let u = l.unit("F", "fonds", None);
    let (_, book) = l.go("POST", "/books", json!({ "titolo": "Un libro", "autori": [{ "nome": "Maria Rossi" }] }));
    let author = l.get(&format!("/books/{}", book["id"]))["autori"][0]["id"].as_i64().unwrap();
    // a name not yet known is made, and made once
    for _ in 0..2 { assert_eq!(l.go("PUT", &format!("/archives/units/{u}"), json!({ "soggetti": [{ "nome": "Rossi, Maria", "type": "person", "role": "creator" }, { "nome": "rossi, maria", "role": "subject" }] })).0, 200); }
    let who = l.get("/archives/agents")["items"][0].clone();
    assert_eq!((l.get("/archives/agents")["total"].as_i64(), who["unita"].as_i64()), (Some(1), Some(1)));
    assert_eq!(l.go("PUT", &format!("/archives/agents/{}", who["id"]), json!({ "autore_id": author })).0, 200);
    assert_eq!(l.get(&format!("/archives/agents/{}", who["id"]))["autore"]["libri"], 1);
    let act = l.make("activities", json!({ "title": "Corrispondenza", "agent_id": who["id"], "is_ongoing": true }));
    let place = l.make("places", json!({ "name": "Padova", "place_type": "municipality", "latitude": "45,4", "longitude": 11.9 }));
    assert_eq!(l.go("PUT", &format!("/archives/places/{place}"), json!({ "latitude": 91 })).0, 422);
    let tie = |a: &str, i: i64, z: &str, j: i64| l.go("POST", "/archives/relations", json!({ "da_tipo": a, "da_id": i, "a_tipo": z, "a_id": j, "ric_predicate": "isAssociatedWith" }));
    assert_eq!(tie("unita", u, "attivita", act).0, 201);
    assert_eq!(tie("unita", u, "attivita", act).0, 409);
    assert_eq!(tie("luoghi", place, "unita", u).0, 201);
    assert_eq!(tie("unita", u, "unita", u).0, 422);
    assert_eq!(tie("unita", u, "luoghi", 999).0, 404);
    let r = l.get(&format!("/archives/units/{u}"))["relazioni"].clone();
    assert_eq!(r.as_array().unwrap().iter().map(|x| (x["nome"].as_str().unwrap(), x["arriva"].as_i64().unwrap())).collect::<Vec<_>>(), [("Corrispondenza", 0), ("Padova", 1)]);
    // whoever goes takes its relations with it
    assert_eq!(l.go("DELETE", &format!("/archives/activities/{act}"), json!({})).0, 200);
    assert_eq!(l.get(&format!("/archives/units/{u}"))["relazioni"].as_array().unwrap().len(), 1);
}

#[test]
fn files_are_known_by_what_they_hold_and_come_back_with_a_copy() {
    let l = Lib::new();
    let u = l.unit("F", "fonds", None);
    let add = |n: &str, b: Vec<u8>| l.raw("POST", &format!("/archives/units/{u}/files?nome={n}"), b);
    assert_eq!(add("pagina.html", b"<script>alert(1)</script>".to_vec()).0, 422);
    let (s, p) = add("lettera.pdf", b"%PDF-1.4 prova".to_vec());
    assert_eq!((s, p["mime"].as_str()), (201, Some("application/pdf")));
    let (_, i) = add("..%2F..%2Fscansione.txt", png());
    assert_eq!((i["mime"].as_str(), i["nome"].as_str()), (Some("image/png"), Some("scansione.txt")));
    assert_eq!(l.get("/archives/units")["items"][0]["immagine"], i["file"]);
    assert_eq!(l.get(&format!("/covers/a{u}?v={}", i["file"].as_str().unwrap()))["mime"], "image/png");
    assert_eq!(l.get(&format!("/archives/files/{}", p["id"]))["name"], "lettera.pdf");

    let zip = l.dir.path().join("tutto.zip");
    pinakes_core::exchange::backup_to(&l.app, &zip).unwrap();
    let other = Lib::new();
    pinakes_core::exchange::restore(&other.app, std::fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(other.get(&format!("/archives/files/{}", p["id"]))["n"], 14);
    assert_eq!(other.get("/archives/units")["items"][0]["allegati"], 2);

    // deleted, a file stays for as long as a copy may want it back
    let file = l.dir.path().join("copertine").join(p["file"].as_str().unwrap());
    assert_eq!(l.go("DELETE", &format!("/archives/units/{u}"), json!({})).0, 200);
    assert!(file.exists());
    let copy = l.get("/copies")["items"].as_array().unwrap().iter().find(|c| c["motivo"] == "eliminazione" || c["perche"] == "eliminazione").cloned();
    assert!(copy.is_some(), "{}", l.get("/copies"));
}

#[test]
fn a_file_of_another_format_comes_and_goes() {
    let l = Lib::new();
    let f = l.unit("F", "fonds", None);
    l.unit("F.1", "file", Some(f));
    let (name, bytes) = match l.app.handle(Req::new("GET", "/api/archives/export?formato=marcxml", vec![])) { Reply::File { name, bytes, .. } => (name, bytes), _ => panic!() };
    assert_eq!(name, "archivio.marc.xml");
    let o = Lib::new();
    assert_eq!(o.raw("POST", "/archives/import", bytes.clone()).1["nuovi"], 2);
    assert_eq!(o.get("/archives/units?tutti=1")["total"], 0);
    assert_eq!(o.raw("POST", "/archives/import?esegui=1", bytes).1["nuovi"], 2);
    let top = o.get("/archives/units")["items"][0].clone();
    assert_eq!(top["dentro"], 1);
    assert_eq!(o.get("/archives/units?q=titolo")["total"], 2);
    for x in ["ead3", "danmarc2", "dc", "mets", "rico"] { assert!(l.get(&format!("/archives/export?formato={x}&ids={f}"))["n"].as_i64().unwrap() > 200, "{x}"); }
}
