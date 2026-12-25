//! Extensions: files that describe, permissions given one at a time, and nothing that works without them.
mod common;
use common::*;
use pinakes_core::{scrape::{Fetch, Key, Page}, App, Req};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn model(n: &str) -> Value { serde_json::from_slice(&std::fs::read(format!("{}/../docs/extensions/{n}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap() }
fn put(l: &Lib, v: &Value, may: Value) -> Value { l.post("/api/extensions", json!({ "file": v.to_string(), "permessi": may })) }
fn place(l: &Lib, v: &Value) -> String { let (s, b) = l.send("/api/extensions/look", v.to_string().as_bytes()); if s < 300 { "ok".into() } else { assert_eq!(s, 422); b["data"]["dove"].as_str().unwrap().into() } }

#[test]
fn the_models_of_the_guide_are_good_and_ask_one_thing_at_a_time() {
    let l = lib();
    for n in ["bibtex", "sepia", "catalogue"] { assert_eq!(place(&l, &model(n)), "ok", "{n}"); }
    let v = l.send("/api/extensions/look", model("catalogue").to_string().as_bytes()).1;
    let ids: Vec<&str> = v["permessi"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["rete:0", "copertine:0", "importa:1"]);
    assert_eq!(v["permessi"][0]["macchine"], json!(["catalogue.example.org"]));
    assert_eq!(v["permessi"][1]["macchine"], json!(["catalogue.example.org", "images.example.org"]));
    assert!(v["permessi"].as_array().unwrap().iter().all(|p| p["dato"] == false) && v["presente"].is_null());
    assert_eq!(l.get("/api/extensions")["items"], json!([]), "looking at a file keeps nothing");
}

#[test]
fn a_file_that_says_more_than_it_may_is_refused_whole() {
    let l = lib();
    let with = |n: &str, at: &str, x: Value| { let mut v = model(n); *v.pointer_mut(at).unwrap_or_else(|| panic!("{at}")) = x; place(&l, &v) };
    let add = |n: &str, at: &str, k: &str, x: Value| { let mut v = model(n); v.pointer_mut(at).unwrap()[k] = x; place(&l, &v) };
    for (k, x) in [("script", json!("alert(1)")), ("permessi", json!(["rete:0"]))] { assert_eq!(add("bibtex", "", k, x), format!(".{k}")); }
    assert_eq!(add("bibtex", "/parti/0", "comando", json!("rm")), "parti[0].comando");
    assert_eq!(with("bibtex", "/versione", json!(2)), "versione");
    assert_eq!(with("bibtex", "/id", json!("../x")), "id");
    assert_eq!(with("bibtex", "/nome", json!("Bib\u{202e}xet")), "nome");
    assert_eq!(with("bibtex", "/parti/0/tipo", json!("programma")), "parti[0].tipo");
    for x in ["html", "exe", "svg", "js", "command"] { assert_eq!(with("bibtex", "/parti/0/estensione", json!(x)), "parti[0].estensione", "{x}"); }
    assert_eq!(with("bibtex", "/parti/0/righe/1", json!("%private_comment%")), "parti[0].righe[1]: %private_comment%");
    // the machine asked is public, always the same, and never in clear
    for x in ["http://catalogue.example.org/{isbn}", "https://{isbn}.example.org/", "https://192.168.1.1/{isbn}", "https://169.254.169.254/{isbn}", "https://127.0.0.1/{isbn}", "https://a:b@example.org/{isbn}", "https://example.org:8443/{isbn}", "https://example.org/", "file:///{isbn}"] { assert_eq!(with("catalogue", "/parti/0/indirizzo", json!(x)), "parti[0].indirizzo", "{x}"); }
    for x in ["Host", "Cookie", "X-A\r\nHost", "authorization"] { assert_eq!(with("catalogue", "/parti/0/chiave/intestazione", json!(x)), "parti[0].chiave.intestazione", "{x:?}"); }
    for x in ["127.0.0.1", "http://a.org", "localhost"] { assert_eq!(with("catalogue", "/parti/0/copertine", json!([x])), "parti[0].copertine", "{x}"); }
    assert_eq!(with("catalogue", "/parti/0/nome", json!("SBN")), "parti[0].nome", "nobody passes for a catalogue of the program");
    assert_eq!(add("catalogue", "/parti/0/campi", "prezzo", json!("/x")), "parti[0].campi.prezzo");
    assert_eq!(add("catalogue", "/parti/1/colonne", "X", json!("nascosto")), "parti[1].colonne.X.nascosto");
    // a theme changes colours, and every word is still read
    for x in ["red", "#fff", "url(https://x.org)", "#ffffff;}"] { assert_eq!(with("sepia", "/parti/0/chiaro/fondo", json!(x)), "parti[0].chiaro.fondo", "{x}"); }
    assert_eq!(with("sepia", "/parti/0/chiaro/testo", json!("#c0b090")), "parti[0].chiaro.testo / fondo");
    assert_eq!(with("sepia", "/parti/0/scuro/fondo", json!("#fbf6ec")), "parti[0].scuro.fondo");
    assert_eq!(l.send("/api/extensions/look", b"MZ\x90").0, 422);
    assert_eq!(l.send("/api/extensions/look", &vec![b' '; 1024 * 1024 + 1]).0, 422);
    // what was refused by looking is refused by installing too
    let mut v = model("bibtex"); v["script"] = json!("x");
    assert_eq!(l.no("POST", "/api/extensions", json!({ "file": v.to_string(), "permessi": ["esporta:0"] })).0, 422);
    assert_eq!(l.get("/api/extensions")["items"], json!([]));
}

type Asked = Arc<Mutex<Vec<(String, String)>>>;
struct Net(Asked);
impl Fetch for Net {
    fn get(&self, u: &str, k: Key) -> Result<Page, String> {
        self.0.lock().unwrap().push((u.into(), k.map(|k| format!("{}: {}", k.0, k.1)).unwrap_or_default()));
        if !u.starts_with("https://catalogue.example.org/") { return Err("silent".into()); }
        let cover = if u.contains("9788807900389") { "https://images.example.org/1.jpg" } else { "https://altrove.example.net/1.jpg" };
        Ok(Page { status: 200, bytes: json!({ "result": [{ "title": "Il nome della rosa", "authors": [{ "name": "Umberto Eco" }, { "name": "Anna Bo" }], "published": "1980-09", "pages": 503, "publisher": { "x": 1 }, "cover": cover }] }).to_string().into_bytes() })
    }
}

#[test]
fn a_catalogue_added_is_asked_only_when_allowed_and_told_only_the_code() {
    let asked = Asked::default();
    let d = std::env::temp_dir().join(format!("pinakes-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(App::with(&d, Box::new(Net(asked.clone()))).unwrap(), d);
    l.put("/api/settings", json!({ "lingua": "it" }));
    let mine = || asked.lock().unwrap().iter().filter(|a| a.0.contains("catalogue.example.org")).cloned().collect::<Vec<_>>();
    put(&l, &model("catalogue"), json!(["copertine:0", "importa:1", "tutto", "rete:9"]));
    assert_eq!(l.get("/api/extensions")["items"][0]["permessi"].as_array().unwrap().iter().filter(|p| p["dato"] == true).count(), 2, "what is not in the file is not allowed");
    assert_eq!(l.no("GET", "/api/lookup?isbn=9788807900389", Value::Null).0, 502);
    assert_eq!(l.no("POST", "/api/extensions/my-catalogue/test", json!({ "isbn": "9788807900389" })).0, 404);
    assert!(mine().is_empty(), "without the permission nothing leaves");

    l.put("/api/extensions/my-catalogue", json!({ "permessi": ["rete:0"] }));
    let b = l.get("/api/lookup?isbn=9788807900389");
    assert_eq!((&b["libro"]["titolo"], &b["libro"]["anno_pubblicazione"], &b["libro"]["numero_pagine"], &b["fonti"]), (&json!("Il nome della rosa"), &json!(1980), &json!(503), &json!(["My catalogue"])), "{b}");
    assert_eq!(b["libro"]["autori"].as_array().unwrap().len(), 2);
    assert!(b["copertine"].as_array().unwrap().is_empty(), "the pictures are a permission of their own");
    assert_eq!(mine(), [("https://catalogue.example.org/books/9788807900389.json".to_string(), "X-Requested-With: PinakesDesktop".to_string())]);

    l.put("/api/extensions/my-catalogue", json!({ "permessi": ["rete:0", "copertine:0"], "parte": 0, "chiave": "segreta" }));
    assert_eq!(l.get("/api/lookup?isbn=9788807900389")["copertine"], json!(["https://images.example.org/1.jpg"]));
    assert_eq!(mine()[1].1, "Authorization: Bearer segreta");
    assert!(l.get("/api/lookup?isbn=9788806219390")["copertine"].as_array().unwrap().is_empty(), "nor from a machine that was not named");
    let e = l.get("/api/extensions");
    assert!(e["items"][0]["permessi"][0]["chiave_data"] == true && !e.to_string().contains("segreta"));
    assert_eq!(l.no("PUT", "/api/extensions/my-catalogue", json!({ "parte": 0, "chiave": "a\r\nHost: x" })).0, 422);
    assert_eq!(l.post("/api/extensions/my-catalogue/test", json!({ "isbn": "9788807900389" }))["items"][0]["stato"], "ok");

    // the same name with another machine starts again from nothing: no permission, no key
    let mut v = model("catalogue"); v["parti"][0]["indirizzo"] = json!("https://altrove.example.org/{isbn}");
    let seen = l.send("/api/extensions/look", v.to_string().as_bytes()).1;
    assert_eq!((&seen["permessi"][0]["dato"], &seen["permessi"][0]["chiave_data"], &seen["presente"]["nome"]), (&json!(false), &json!(false), &json!("My catalogue")));
    put(&l, &v, json!(["rete:0"]));
    asked.lock().unwrap().clear();
    let _ = l.call("GET", "/api/lookup?isbn=9788807900389", Value::Null);
    assert!(asked.lock().unwrap().iter().all(|a| !a.1.contains("segreta")));
    // while one that has not changed keeps both
    let mut v = model("catalogue"); put(&l, &v, json!(["rete:0"])); l.put("/api/extensions/my-catalogue", json!({ "parte": 0, "chiave": "segreta" }));
    v["rilascio"] = json!("2");
    let seen = l.send("/api/extensions/look", v.to_string().as_bytes()).1;
    assert_eq!((&seen["permessi"][0]["dato"], &seen["permessi"][0]["chiave_data"]), (&json!(true), &json!(true)));
    l.del("/api/extensions/my-catalogue");
    assert_eq!(l.no("GET", "/api/lookup?isbn=9788807900389", Value::Null).0, 502);
}

#[test]
fn a_way_in_reads_the_columns_of_another_program() {
    let l = lib();
    put(&l, &model("catalogue"), json!([]));
    let csv = "Book;Written by;Finished;Stars;Secret\nDune;Frank Herbert;y;5;x\nEmma;Jane Austen;N;;x\n;;;;\n".as_bytes();
    assert_eq!(l.send("/api/import?esegui=1&estensione=my-catalogue.1", csv).0, 404, "not allowed yet");
    l.put("/api/extensions/my-catalogue", json!({ "permessi": ["importa:1"] }));
    assert_eq!(l.get("/api/extensions/ways")["importazioni"], json!([{ "id": "my-catalogue.1", "nome": "List of my old program", "file": null }]));
    let (s, r) = l.send("/api/import?estensione=my-catalogue.1", csv);
    assert_eq!((s, &r["nuovi"], &r["errori"]), (200, &json!(2), &json!([])), "{r}");
    assert_eq!(l.get("/api/books")["total"], 0, "looking first adds nothing");
    l.send("/api/import?esegui=1&estensione=my-catalogue.1", csv);
    let b = l.get("/api/books?q=Dune")["items"][0].clone();
    let b = l.get(&format!("/api/books/{}", b["id"]));
    assert_eq!((&b["autori"][0]["nome"], &b["stato_lettura"], &b["rating"], &b["from_where"]), (&json!("Frank Herbert"), &json!("letto"), &json!(5), &json!("Old program")), "{b}");
    assert_eq!(l.send("/api/import?estensione=my-catalogue.1", b"A;B\n1;2\n").0, 422);
}

#[test]
fn a_way_out_writes_the_lines_that_have_something_to_say() {
    let l = lib();
    put(&l, &model("bibtex"), json!([]));
    l.book(json!({ "titolo": "Pane & vino {bis} %autori%", "autori": [{ "nome": "Ignazio Silone" }, { "nome": "Anna Bo", "ruolo": "co-autore" }], "anno_pubblicazione": 1937, "private_comment": "mia" }));
    l.book(json!({ "titolo": "Da comprare", "is_desiderata": true }));
    assert_eq!(l.no("GET", "/api/export/extension?estensione=bibtex.0", Value::Null).0, 404);
    l.put("/api/extensions/bibtex", json!({ "permessi": ["esporta:0"] }));
    let t = String::from_utf8(l.file("/api/export/extension?estensione=bibtex.0")).unwrap();
    assert_eq!(t, "@book{pinakes1,\n  title = {Pane \\& vino \\{bis\\} \\%autori\\%},\n  author = {Ignazio Silone and Anna Bo},\n  year = {1937},\n}\n");
    // each kind of file is kept whole, whatever the title says
    for (kind, how, line, want) in [("json", "json", "\"%titolo%\"", "\"a\\\"b<\\n=1\""), ("xml", "xml", "<t>%titolo%</t>", "<t>a&quot;b&lt;\n=1</t>"), ("csv", "csv", "\"%titolo%\"", "\"a\"\"b<\n=1\"")] {
        let l = lib();
        l.book(json!({ "titolo": "x", "review": "a\"b<\n=1" }));
        let v = json!({ "formato": "pinakes-estensione", "versione": 1, "id": "prova", "nome": "Prova", "parti": [{ "tipo": "esportazione", "nome": "Prova", "estensione": kind, "protezione": how, "righe": [line.replace("titolo", "recensione")] }] });
        put(&l, &v, json!(["esporta:0"]));
        assert_eq!(String::from_utf8(l.file("/api/export/extension?estensione=prova.0")).unwrap(), want, "{kind}");
    }
}

#[test]
fn a_look_and_a_language_come_and_go_with_their_permission() {
    let l = lib();
    assert!(l.get("/api/settings")["colori"].is_null());
    put(&l, &model("sepia"), json!([]));
    assert!(l.get("/api/settings")["colori"].is_null());
    l.put("/api/extensions/sepia", json!({ "permessi": ["tema:0"] }));
    assert_eq!(l.get("/api/settings")["colori"]["scuro"]["--page"], "#1b1611");
    let mut other = model("sepia"); other["id"] = json!("altro"); other["parti"][0]["chiaro"]["fondo"] = json!("#ffffff");
    put(&l, &other, json!(["tema:0"]));
    assert_eq!(l.get("/api/settings")["colori"]["chiaro"]["--page"], "#ffffff", "the last allowed is the one that is seen");
    assert_eq!(l.get("/api/extensions")["items"].as_array().unwrap().iter().filter(|e| e["permessi"][0]["dato"] == true).count(), 1);

    let v = |phrases: Value| json!({ "formato": "pinakes-estensione", "versione": 1, "id": "arabo", "nome": "العربية", "parti": [{ "tipo": "lingua", "nome": "العربية", "codice": "ar", "frasi": phrases }] });
    assert_eq!(place(&l, &v(json!({ "Titoli: {n}": "الكتب" }))), "parti[0].frasi.Titoli: {n}", "a blank that is lost would hide a number");
    assert_eq!(place(&l, &v(json!({ "Titolo": ["x"] }))), "parti[0].frasi.Titolo");
    assert_eq!(l.no("PUT", "/api/settings", json!({ "lingua": "ar" })).0, 422);
    put(&l, &v(json!({ "Titolo": "العنوان", "Non più usata": "x" })), json!([]));
    assert_eq!(l.no("PUT", "/api/settings", json!({ "lingua": "ar" })).0, 422);
    l.put("/api/extensions/arabo", json!({ "permessi": ["lingua:0"] }));
    assert_eq!(l.get("/api/settings")["lingue"], json!([["ar", "العربية"]]));
    l.put("/api/settings", json!({ "lingua": "ar" }));
    let w = l.get("/api/words");
    assert_eq!((&w["Titolo"], &w["Autore"], &w["Non più usata"]), (&json!("العنوان"), &json!("Author"), &Value::Null), "what is missing is in English");
    l.book(json!({ "titolo": "Uno" }));
    assert!(String::from_utf8(l.file("/api/export/page")).unwrap().contains("<html lang=\"ar\" dir=\"rtl\">"));
    l.del("/api/extensions/arabo");
    assert_eq!(l.get("/api/settings")["lingua"], "en", "nobody is left in a language that is gone");
}

#[test]
fn a_library_from_elsewhere_brings_no_extension_already_allowed() {
    let (a, b) = (lib(), lib());
    a.book(json!({ "titolo": "Uno" }));
    put(&a, &model("catalogue"), json!(["rete:0"]));
    put(&b, &model("sepia"), json!(["tema:0"]));
    let zip = a.file("/api/backup");
    let raw = a.file("/api/export/json");
    assert!(!String::from_utf8(raw).unwrap().contains("catalogue.example.org"));
    let (s, r) = b.send("/api/restore", &zip);
    assert!(s < 300, "{r}");
    let l = b.get("/api/extensions");
    assert_eq!((l["items"].as_array().unwrap().len(), &l["items"][0]["id"], b.get("/api/books")["total"].as_i64()), (1, &json!("sepia"), Some(1)), "{l}");
    // the door of the programs does not know them
    assert!(matches!(b.0.handle(Req::new("GET", "/api/extensions", vec![])), pinakes_core::Reply::Json(200, _)));
}
