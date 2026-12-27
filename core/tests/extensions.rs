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
    assert_eq!(l.get("/api/lookup?isbn=9788807900389")["copertine"], json!(["https://images.example.org/1.jpg#solo=catalogue.example.org,images.example.org"]));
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

    let v = |phrases: Value| json!({ "formato": "pinakes-estensione", "versione": 1, "id": "persiano", "nome": "فارسی", "parti": [{ "tipo": "lingua", "nome": "فارسی", "codice": "fa", "frasi": phrases }] });
    assert_eq!(place(&l, &v(json!({ "Titoli: {n}": "کتاب‌ها" }))), "parti[0].frasi.Titoli: {n}", "a blank that is lost would hide a number");
    assert_eq!(place(&l, &v(json!({ "Titolo": ["x"] }))), "parti[0].frasi.Titolo");
    assert_eq!(l.no("PUT", "/api/settings", json!({ "lingua": "fa" })).0, 422);
    put(&l, &v(json!({ "Titolo": "عنوان", "Non più usata": "x" })), json!([]));
    assert_eq!(l.no("PUT", "/api/settings", json!({ "lingua": "fa" })).0, 422);
    l.put("/api/extensions/persiano", json!({ "permessi": ["lingua:0"] }));
    assert_eq!(l.get("/api/settings")["lingue"], json!([["fa", "فارسی"]]));
    l.put("/api/settings", json!({ "lingua": "fa" }));
    let w = l.get("/api/words");
    assert_eq!((&w["Titolo"], &w["Autore"], &w["Non più usata"]), (&json!("عنوان"), &json!("Author"), &Value::Null), "what is missing is in English");
    l.book(json!({ "titolo": "Uno" }));
    assert!(String::from_utf8(l.file("/api/export/page")).unwrap().contains("<html lang=\"fa\" dir=\"rtl\">"));
    l.del("/api/extensions/persiano");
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

fn tongue(frasi: Value) -> Value { json!({ "formato": "pinakes-estensione", "versione": 1, "id": "prova", "nome": "Prova", "parti": [{ "tipo": "lingua", "nome": "Prova", "codice": "eo", "frasi": frasi }] }) }

#[test]
fn a_translation_brings_no_path_and_no_tag() {
    let l = lib();
    for (k, s) in [("Libro", "../../fuori"), ("Libro", "a\\b"), ("Note", "<img src=x>"), ("Questa parte la riscrive Pinakes: quello che aggiungi fuori dai due segni resta.", "x --> y"), ("in tasca", "/tmp/x")] {
        assert_eq!(place(&l, &tongue(json!({ k: s }))), format!("parti[0].frasi.{k}"), "{s}");
    }
    assert_eq!(place(&l, &tongue(json!({ "Libro": "Libro", "Note": "Notoj" }))), "ok");
}

#[test]
fn a_translation_already_here_writes_only_in_the_folder_chosen() {
    let l = lib();
    let sign = "Questa parte la riscrive Pinakes: quello che aggiungi fuori dai due segni resta.";
    put(&l, &tongue(json!({ "Libro": "Libro" })), json!(["lingua:0"]));
    l.put("/api/settings", json!({ "lingua": "eo" }));
    // as if it had been kept by something that does not look at it
    {
        let c = l.0.db();
        let mut all: Value = serde_json::from_str(&c.query_row("SELECT valore FROM impostazioni WHERE chiave = 'estensioni'", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
        all["prova"]["contenuto"]["parti"][0]["frasi"] = json!({ "Libro": "../fuori", "Note": "<img src=x onerror=y> -->", "in tasca": "../../fuori/x", "La mia biblioteca": "</script><b>", "Desiderato": "<i>", sign: "x --> <script>y</script>" });
        c.execute("UPDATE impostazioni SET valore = ? WHERE chiave = 'estensioni'", [all.to_string()]).unwrap();
    }
    let id = l.book(json!({ "titolo": "???" }));
    l.post(&format!("/api/books/{id}/notes"), json!({ "testo": "una" }));
    l.book(json!({ "titolo": "Voglio", "is_desiderata": true }));
    let up = l.1.with_extension("note");
    let _ = std::fs::remove_dir_all(&up);
    let to = up.join("dentro");
    std::fs::create_dir_all(&to).unwrap();
    assert_eq!(l.post("/api/export/markdown", json!({ "cartella": to.display().to_string() }))["nuovi"], 1);
    let names = |d: &std::path::Path| std::fs::read_dir(d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
    assert_eq!(names(&up), ["dentro"]);
    assert_eq!(names(&to), [format!("fuori {id}.md")]);
    let s = std::fs::read_to_string(to.join(&names(&to)[0])).unwrap();
    assert_eq!((s.matches("-->").count(), s.contains("<img"), s.contains("<script")), (2, false, false), "{s}");
    for u in ["/api/export/page", "/api/pocket"] {
        let pinakes_core::Reply::File { name, bytes, .. } = l.0.handle(Req::new("GET", u, vec![])) else { panic!("{u}") };
        let s = String::from_utf8(bytes).unwrap();
        assert!(!name.contains(['/', '\\']) && !s.contains("<b><") && !s.contains("</script><b>") && !s.contains("<i>"), "{u} {name}");
    }
    std::fs::remove_dir_all(&up).unwrap();
}

#[test]
fn a_title_is_never_a_formula_in_a_table() {
    let v = |kind: &str, lines: Value| json!({ "formato": "pinakes-estensione", "versione": 1, "id": "prova", "nome": "Prova", "parti": [{ "tipo": "esportazione", "nome": "Prova", "estensione": kind, "righe": lines }] });
    for (kind, line, text, want) in [
        ("csv", "\"%recensione%\"", "=1+1", "\"'=1+1\""), ("csv", "\"%recensione%\"", " @x\";\"=1", "\"' @x\"\";\"\"=1\""), ("csv", "\"%recensione%\"", "\n=1", "\"'\n=1\""),
        ("tsv", "%recensione%", "+1", "'+1"), ("tsv", "%recensione%", "a\t=1\n=2\r-3", "a =1 =2 -3"), ("tsv", "%recensione%", "\"=1\"", "'\"=1\""), ("tsv", "%recensione%", "\t-1", "' -1"),
    ] {
        let l = lib();
        l.book(json!({ "titolo": "x" }));
        l.0.db().execute("UPDATE libri SET review = ?", [text]).unwrap();
        put(&l, &v(kind, json!([line])), json!(["esporta:0"]));
        assert_eq!(String::from_utf8(l.file("/api/export/extension?estensione=prova.0")).unwrap(), want, "{kind} {text:?}");
    }
    // the safety of a table is not for the file to choose, nor to go round
    let l = lib();
    let mut w = v("csv", json!(["\"%titolo%\"\n"])); w["parti"][0]["protezione"] = json!("nessuna");
    assert_eq!(place(&l, &w), "parti[0].protezione");
    for (kind, bad) in [("csv", "=1+1;"), ("csv", "\"a\";@x\n"), ("csv", "\"=1\"\n"), ("csv", "a, -1"), ("csv", "%titolo%\n"), ("csv", "a\"%titolo%\"\n"), ("csv", "\"%titolo%\n"), ("tsv", "a\t=1"), ("tsv", "\"%titolo%\""), ("tsv", "a\n+1")] {
        assert_eq!(place(&l, &v(kind, json!([bad]))), "parti[0].righe", "{kind} {bad:?}");
    }
    let mut w = v("tsv", json!(["%titolo%"])); w["parti"][0]["tra"] = json!("\n="); assert_eq!(place(&l, &w), "parti[0].righe");
    // one line for each cell, so that a cell with nothing in it leaves the others in their place
    let mut w = v("csv", json!(["\"%titolo%\"", ";", "\"%autori%\"", ";", "\"%anno%\"", "\n"])); w["parti"][0]["inizio"] = json!("Title;Author;Year\n");
    l.book(json!({ "titolo": "-Uno", "anno_pubblicazione": 1937 }));
    put(&l, &w, json!(["esporta:0"]));
    assert_eq!(String::from_utf8(l.file("/api/export/extension?estensione=prova.0")).unwrap(), "Title;Author;Year\n\"'-Uno\";;\"1937\"\n");
}

#[test]
fn a_cover_comes_only_from_the_machines_that_were_named_also_after_a_turn() {
    use pinakes_core::scrape::{walk, Step};
    let asked = Asked::default();
    let d = std::env::temp_dir().join(format!("pinakes-extc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(App::with(&d, Box::new(Net(asked.clone()))).unwrap(), d);
    put(&l, &model("catalogue"), json!(["rete:0", "copertine:0"]));
    // the list goes with the address to the moment when the picture is downloaded, however much later
    let u = l.get("/api/lookup?isbn=9788807900389")["copertine"][0].as_str().unwrap().to_string();
    l.post("/api/books", json!({ "titolo": "Uno", "copertina_url": u }));
    let sent = asked.lock().unwrap().iter().filter(|a| a.0.contains("images.example.org")).map(|a| a.0.clone()).next_back().unwrap();
    let go = |from: &str, key: Key, to: &str| {
        let mut seen = vec![];
        let r = walk(from, key, &mut |u, _| { seen.push(u.to_string()); Ok(if seen.len() == 1 { Step::On(to.into()) } else { Step::Page(Page { status: 200, bytes: vec![] }) }) });
        (r.is_ok(), seen.len())
    };
    assert_eq!(go(&sent, None, "https://catalogue.example.org/2.jpg"), (true, 2));
    assert_eq!(go(&sent, None, "/2.jpg"), (true, 2));
    for to in ["https://altrove.example.net/1.jpg", "http://images.example.org/1.jpg", "https://127.0.0.1/1.jpg", "https://192.168.1.1/", "https://images.example.org.altrove.net/", "https://altrove.example.net/1.jpg#solo=altrove.example.net"] { assert_eq!(go(&sent, None, to), (false, 1), "{to}"); }
    // the question to the catalogue never leaves its machine
    let k = Some(("X-Requested-With", "PinakesDesktop"));
    assert_eq!(go("https://catalogue.example.org/1", k, "/2"), (true, 2));
    for to in ["https://altrove.example.net/", "http://catalogue.example.org/", "https://127.0.0.1/"] { assert_eq!(go("https://catalogue.example.org/1", k, to), (false, 1), "{to}"); }
    // what is not of an extension turns as before, and never towards the house
    assert_eq!(go("https://covers.openlibrary.org/1", None, "https://archive.org/1"), (true, 2));
    assert_eq!(go("https://covers.openlibrary.org/1", None, "http://10.0.0.1/"), (false, 1));
}
