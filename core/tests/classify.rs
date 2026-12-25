//! How things are sorted: genres, Dewey classes, authors and publishers, and the details of a catalogue.
mod common;
use common::*;
use serde_json::{json, Value};

fn names(v: &Value) -> Vec<&str> { v["items"].as_array().unwrap().iter().map(|x| x["nome"].as_str().unwrap()).collect() }

#[test]
fn details_of_a_catalogue_are_written_and_kept() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Con i dettagli", "peso": "0,4", "extra": { "lccn": "2011934", "note_varie": " due ", "file_url": "https://esempio.test/a.pdf", "sconosciuto": "x" } }));
    let at = format!("/api/books/{id}");
    let b = l.get(&at);
    assert_eq!(b["extra"], json!({ "lccn": "2011934", "note_varie": "due", "file_url": "https://esempio.test/a.pdf" }), "only what is known, trimmed");
    assert_eq!(b["peso"], 0.4);
    l.put(&at, json!({ "extra": { "note_varie": "", "oclc": "9" } }));
    assert_eq!(l.get(&at)["extra"], json!({ "lccn": "2011934", "file_url": "https://esempio.test/a.pdf", "oclc": "9" }), "what is not named stays");
    l.put(&at, json!({ "titolo": "Altro titolo" }));
    assert_eq!(l.get(&at)["extra"]["oclc"], "9");
    for bad in ["javascript:alert(1)", "file:///etc/passwd", "esempio"] {
        assert_eq!(l.no("PUT", &at, json!({ "extra": { "file_url": bad } })).0, 422, "{bad}");
    }
    assert_eq!(l.no("PUT", &at, json!({ "extra": { "lccn": "x".repeat(501) } })).0, 422);
    assert_eq!(l.get(&at)["extra"]["lccn"], "2011934", "a refusal changes nothing");
}

#[test]
fn details_leave_with_the_whole_sheet_and_come_back() {
    let l = lib();
    let x = json!({ "data_pubblicazione": "26 agosto 2025", "physical_description": "312 p.", "lc_classification": "PQ1", "other_call_number": "B 7", "lccn": "1", "oclc": "2", "barcode": "3", "bcid": "4", "work_id": "5", "source": "Libreria", "file_url": "https://esempio.test/a", "audio_url": "http://esempio.test/b", "comment": "Bello", "note_varie": "=1+1" });
    let id = l.book(json!({ "titolo": "Va e torna", "peso": 1.5, "dimensioni": "21 cm", "issn": "1234-567X", "tipo_acquisizione": "Regalo", "original_languages": "Inglese", "extra": x }));
    let m = lib();
    assert_eq!(m.send("/api/import?esegui=1", &l.file("/api/export?formato=completo")).1["nuovi"], 1);
    let (a, b) = (l.get(&format!("/api/books/{id}")), m.get("/api/books/1"));
    for k in ["extra", "peso", "dimensioni", "issn", "tipo_acquisizione", "original_languages"] { assert_eq!(a[k], b[k], "{k}"); }
    // a cell that makes no sense is left out, the book comes in all the same
    let m = lib();
    assert_eq!(m.send("/api/import?esegui=1", "titolo;issn;peso;file_url\nStorta;boh;tanto;javascript:x\n".as_bytes()).1["nuovi"], 1);
    let b = m.get("/api/books/1");
    assert!(b["issn"].is_null() && b["peso"].is_null() && b["extra"] == json!({}), "{b}");
}

#[test]
fn dewey_is_opened_one_level_at_a_time() {
    let l = lib();
    let codes = |p: &str| l.get(&format!("/api/dewey?dentro={p}"))["items"].as_array().unwrap().iter().map(|x| x["codice"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(codes("").len(), 10);
    assert!(codes("800").contains(&"850".into()) && !codes("800").contains(&"853".into()) && !codes("800").contains(&"800".into()));
    assert!(codes("850").contains(&"853".into()));
    assert!(codes("niente").is_empty());
}

#[test]
fn a_genre_goes_with_what_is_under_it_only_when_asked() {
    let l = lib();
    let g = |n: &str, p: Value| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].clone();
    let a = g("Ceppo", Value::Null);
    let b = g("Ramo", a.clone());
    let c = g("Foglia", b.clone());
    let other = g("Vicino", Value::Null);
    let id = l.book(json!({ "titolo": "Sulla foglia", "genere_id": c }));
    let near = l.book(json!({ "titolo": "Dal vicino", "genere_id": other }));
    let s = l.post("/api/shelves", json!({ "scaffale": "Riservato", "genere_id": b }))["id"].clone();
    assert_eq!(l.no("DELETE", &format!("/api/genres/{a}"), Value::Null).0, 409);
    assert_eq!(l.get(&format!("/api/genres/{a}"))["libri"], 1);
    l.del(&format!("/api/genres/{a}?tutto=1"));
    for x in [&a, &b, &c] { assert_eq!(l.no("GET", &format!("/api/genres/{x}"), Value::Null).0, 404); }
    let x = l.get(&format!("/api/books/{id}"));
    assert!(x["genere_id"].is_null() && x["titolo"] == "Sulla foglia", "the book stays");
    assert_eq!(l.get("/api/books?q=foglia")["total"], 1, "found by its title");
    assert_eq!(l.get("/api/books?q=ceppo")["total"], 0, "and no more by the genre");
    assert!(l.get(&format!("/api/shelves/{s}"))["genere_id"].is_null());
    assert_eq!(l.get(&format!("/api/books/{near}"))["genere_id"], other);
}

#[test]
fn groups_of_genres_are_added_once_and_touch_nothing() {
    let l = lib();
    let before = l.get("/api/genres");
    assert_eq!(names(&before).len(), 181, "the tree Pinakes installs");
    // one of them is here already, written another way
    let music = l.post("/api/genres", json!({ "nome": "musica" }))["id"].clone();
    let jazz = l.post("/api/genres", json!({ "nome": "Jazz", "parent_id": music }))["id"].clone();
    let g = l.get("/api/genres/groups");
    let of = |g: &Value, k: &str| g["items"].as_array().unwrap().iter().find(|x| x["id"] == k).unwrap().clone();
    let m = of(&g, "musica");
    assert_eq!(m["mancano"].as_u64().unwrap() as usize, m["voci"].as_array().unwrap().len() - 1);
    let added = l.post("/api/genres/groups", json!({ "gruppi": ["musica", "saggistica"] }))["aggiunti"].as_u64().unwrap() as usize;
    let now = l.get("/api/genres");
    assert_eq!(now["items"].as_array().unwrap().len(), 183 + added);
    let rock = now["items"].as_array().unwrap().iter().find(|x| x["nome"] == "Rock").unwrap();
    assert_eq!(rock["parent_id"], music, "it goes under the one there was");
    assert_eq!(l.get(&format!("/api/genres/{jazz}"))["nome"], "Jazz");
    assert_eq!(l.post("/api/genres/groups", json!({ "gruppi": ["musica", "saggistica"] }))["aggiunti"], 0);
    assert_eq!(of(&l.get("/api/genres/groups"), "musica")["mancano"], 0);
    assert_eq!(l.no("POST", "/api/genres/groups", json!({ "gruppi": ["boh"] })).0, 422);
    for (tongue, name) in [("en", "Comics"), ("fr", "Bandes dessinées"), ("de", "Comics"), ("da", "Tegneserier")] {
        l.put("/api/settings", json!({ "lingua": tongue }));
        assert_eq!(of(&l.get("/api/genres/groups"), "fumetti")["nome"], name, "{tongue}");
    }
}

#[test]
fn names_have_their_letter_and_go_together_or_not_at_all() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "autori": [{ "nome": "Elsa Morante", "ruolo": "principale" }], "editori": ["Einaudi"] }));
    let b = l.get(&format!("/api/books/{id}"));
    let free: Vec<Value> = ["Émile Zola", "883 Gruppo"].iter().map(|n| l.post("/api/authors", json!({ "nome": n }))["id"].clone()).collect();
    let all = l.get("/api/authors");
    let letter = |n: &str| all["items"].as_array().unwrap().iter().find(|x| x["nome"] == n).unwrap()["iniziale"].as_str().unwrap().to_string();
    assert_eq!([letter("Elsa Morante"), letter("Émile Zola")], ["M", "Z"]);
    assert_eq!(l.get("/api/publishers")["items"][0]["iniziale"], "E");
    let used = &b["autori"][0]["id"];
    assert_eq!(l.no("POST", "/api/authors/delete", json!({ "ids": [free[0], used] })).0, 409);
    assert_eq!(l.get("/api/authors")["items"].as_array().unwrap().len(), 3, "none of them went");
    assert_eq!(l.post("/api/authors/delete", json!({ "ids": free }))["fatti"], 2);
    assert_eq!(names(&l.get("/api/authors")), ["Elsa Morante"]);
}

#[test]
fn the_wishes_have_their_own_choices() {
    let l = lib();
    let who = |t: &str, a: &str, w: i64| l.book(json!({ "titolo": t, "is_desiderata": w, "autori": [{ "nome": a, "ruolo": "principale" }] }));
    who("In casa", "Anna Casa", 0);
    who("Voluto", "Bruno Voglia", 1);
    assert_eq!(names(&l.get("/api/overview/autore")), ["Anna Casa"]);
    assert_eq!(names(&l.get("/api/overview/autore?desiderata=1")), ["Bruno Voglia"]);
}

#[test]
fn the_lists_of_names_carry_what_they_are_known_by() {
    let l = lib();
    let ed = |n: i64| json!({ "titolo": format!("Libro {n}"), "autori": [{ "nome": "Elsa Morante", "ruolo": "principale" }, { "nome": "Elsa Morante", "ruolo": "traduttore" }], "editori": ["Einaudi"] });
    let ids: Vec<i64> = (1..6).map(|n| l.book(ed(n))).collect();
    l.del(&format!("/api/books/{}", ids[4]));
    for k in ["authors", "publishers"] {
        let x = l.get(&format!("/api/{k}"))["items"][0].clone();
        let got: Vec<i64> = x["opere"].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).collect();
        assert_eq!((x["libri"].as_i64(), got), (Some(4), vec![ids[3], ids[2], ids[1]]), "{k}: the last three, each once, none from the bin");
    }
    let tree = l.get("/api/genres")["items"].clone();
    let leaf = tree.as_array().unwrap().iter().find(|g| g["nome"] == "Romanzo - giallo").or_else(|| tree.as_array().unwrap().iter().find(|g| !g["parent_id"].is_null())).unwrap().clone();
    l.put(&format!("/api/books/{}", ids[0]), json!({ "genere_id": leaf["id"] }));
    let tree = l.get("/api/genres")["items"].clone();
    let with: Vec<&Value> = tree.as_array().unwrap().iter().filter(|g| !g["opere"].is_null()).collect();
    assert!(with.len() == 1 && with[0]["parent_id"].is_null() && with[0]["opere"][0]["id"] == ids[0], "only the main genre shows what is under it: {with:?}");
}

#[test]
fn a_publisher_keeps_its_contacts() {
    let l = lib();
    let all = json!({ "nome": "Casa", "indirizzo": "Via Uno 1", "telefono": "011 1", "email": "a@example.org", "referente_nome": "Ada", "referente_telefono": "011 2", "referente_email": "b@example.org", "codice_fiscale": "123" });
    let id = l.post("/api/publishers", all.clone())["id"].as_i64().unwrap();
    let x = l.get(&format!("/api/publishers/{id}"));
    for (k, v) in all.as_object().unwrap() { assert_eq!(&x[k], v, "{k}"); }
    l.put(&format!("/api/publishers/{id}"), json!({ "telefono": "" }));
    assert!(l.get(&format!("/api/publishers/{id}"))["telefono"].is_null());
}

#[test]
fn the_figures_are_those_of_what_a_click_shows() {
    let l = lib();
    let who = json!([{ "nome": "Suzanne Collins", "ruolo": "principale" }, { "nome": "Alessandra Roccato", "ruolo": "traduttore" }, { "nome": "Simona Brogli", "ruolo": "traduttore" }]);
    l.book(json!({ "titolo": "Hunger games", "autori": who, "editori": ["Mondadori"] }));
    l.book(json!({ "titolo": "Un desiderio", "autori": [{ "nome": "Suzanne Collins", "ruolo": "principale" }], "editori": ["Mondadori"], "is_desiderata": 1 }));
    for (k, f) in [("authors", "autore"), ("publishers", "editore")] {
        for x in l.get(&format!("/api/{k}"))["items"].as_array().unwrap() {
            let shown = l.get(&format!("/api/books?desiderata=0&{f}={}", x["id"]));
            assert_eq!(x["in_casa"], shown["total"], "{x}");
        }
    }
    let x = l.get("/api/authors?q=collins")["items"][0].clone();
    assert!(x["libri"] == 2 && x["in_casa"] == 1 && x["ruoli"] == json!({ "principale": 2 }), "{x}");
    assert_eq!(l.get("/api/authors?q=brogli")["items"][0]["ruoli"], json!({ "traduttore": 1 }));
    // a translator is not offered among the authors, and is found by name
    assert_eq!(names(&l.get("/api/overview/autore")), ["Suzanne Collins"]);
    assert_eq!(names(&l.get("/api/overview/autore?nome=brogli")), ["Simona Brogli"]);
}
