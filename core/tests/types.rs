//! Kinds of items made at home, and the ones that came with version 0.5: comics, video games, board games.
mod common;
use common::*;
use rusqlite::Connection;
use serde_json::{json, Value};

const BUILT_IN: [&str; 8] = ["libro", "disco", "audiolibro", "dvd", "fumetto", "videogioco", "gioco", "altro"];
fn codes(l: &Lib) -> Vec<String> { l.get("/api/types")["items"].as_array().unwrap().iter().map(|t| t["codice"].as_str().unwrap().to_string()).collect() }
fn stamps(l: &Lib) -> String { l.post("/api/types", json!({ "nome": "Francobollo", "icona": "carte", "forma": "larga", "mostra": ["paese", "inventato"] }))["codice"].as_str().unwrap().into() }

#[test]
fn a_kind_made_at_home_is_like_the_others() {
    let l = lib();
    assert_eq!(codes(&l), BUILT_IN);
    let k = stamps(&l);
    assert!(!BUILT_IN.contains(&k.as_str()));
    let t = l.get("/api/types")["items"].as_array().unwrap().iter().find(|t| t["codice"] == k).unwrap().clone();
    assert_eq!((&t["nome"], &t["icona"], &t["forma"], &t["mostra"], &t["di_serie"]), (&json!("Francobollo"), &json!("carte"), &json!("larga"), &json!(["paese"]), &json!(0)));
    // by its code or by its name; a word nobody knows leaves the item a book
    let a = l.book(json!({ "titolo": "Gronchi rosa", "tipo_media": k }));
    let b = l.book(json!({ "titolo": "Penny Black", "tipo_media": "francobollo" }));
    l.book(json!({ "titolo": "Un romanzo", "tipo_media": "boh" }));
    for i in [a, b] { assert_eq!(l.get(&format!("/api/books/{i}"))["tipo_media"], k); }
    assert_eq!(l.titles(&format!("/api/books?media={k}&sort=titolo")), ["Gronchi rosa", "Penny Black"]);
    assert_eq!(l.titles("/api/books?media=libro"), ["Un romanzo"]);
    assert!(l.get("/api/overview")["tipi"].as_array().unwrap().iter().any(|x| x["id"] == k && x["n"] == 2));
    assert!(l.get("/api/options")["media"].as_array().unwrap().contains(&json!(k)));
    // it is lent, and has its label
    l.post("/api/loans", json!({ "libro_id": a, "persona": "Bruno" }));
    assert_eq!(l.titles("/api/books?prestati=1"), ["Gronchi rosa"]);
    assert!(l.file(&format!("/api/labels?misura=50x25&ids={a}")).starts_with(b"%PDF"));
}

#[test]
fn a_kind_is_changed_and_its_items_never_go_with_it() {
    let l = lib();
    let k = stamps(&l);
    let p = format!("/api/types/{k}");
    let (a, b) = (l.book(json!({ "titolo": "Gronchi rosa", "tipo_media": k })), l.book(json!({ "titolo": "Penny Black", "tipo_media": k })));
    assert_eq!(l.put(&p, json!({ "nome": "Bollo", "forma": "alta" }))["codice"], k, "the code stays the same");
    let f = l.post("/api/fields", json!({ "nome": "Dentellatura", "tipo": "numero", "tipo_media": k }))["id"].clone();
    l.post("/api/fields", json!({ "nome": "Filigrana", "tipo": "testo", "tipo_media": k }));
    l.put(&format!("/api/books/{a}"), json!({ "campi": { f.to_string(): 14 } }));
    l.del(&format!("/api/books/{b}"));
    assert_eq!(l.no("DELETE", &p, Value::Null).0, 409);
    assert_eq!(l.no("DELETE", &format!("{p}?sposta=niente"), Value::Null).0, 422);
    assert_eq!(l.no("DELETE", &format!("{p}?sposta={k}"), Value::Null).0, 422);
    l.del(&format!("{p}?sposta=altro"));
    assert_eq!(codes(&l), BUILT_IN);
    let x = l.get(&format!("/api/books/{a}"));
    assert_eq!((&x["tipo_media"], &x["campi"][f.to_string()]), (&json!("altro"), &json!(14)));
    let fields = l.get("/api/fields")["items"].clone();
    assert_eq!((fields.as_array().unwrap().len(), &fields[0]["tipo_media"]), (1, &json!("altro")), "a field with something in it follows the items");
    assert_eq!(l.post(&format!("/api/books/{b}/restore"), Value::Null)["tipo_media"], "altro", "also the one that was in the bin");
}

#[test]
fn what_a_kind_cannot_be() {
    let l = lib();
    let k = stamps(&l);
    for n in ["francobollo", "Libro", "VINYL", "Fumetti", "gioco da tavolo", "Film"] { assert_eq!(l.no("POST", "/api/types", json!({ "nome": n })).0, 409, "{n}"); }
    assert_eq!(l.no("POST", "/api/types", json!({ "nome": "  " })).0, 422);
    assert_eq!(l.no("POST", "/api/types", json!({ "nome": "x".repeat(61) })).0, 422);
    assert_eq!(l.no("POST", "/api/types", json!({ "nome": "Moneta", "icona": "<script>" })).0, 422);
    assert_eq!(l.no("POST", "/api/types", json!({ "nome": "Moneta", "forma": "tonda" })).0, 422);
    for m in ["PUT", "DELETE"] { assert_eq!(l.no(m, "/api/types/disco", json!({ "nome": "Vinile" })).0, 409); }
    assert_eq!(l.no("PUT", "/api/types/nessuno", json!({ "nome": "Vinile" })).0, 404);
    // two names that make the same code
    let a = l.post("/api/types", json!({ "nome": "Penna!" }))["codice"].clone();
    let b = l.post("/api/types", json!({ "nome": "Penna?" }))["codice"].clone();
    assert!(a != b && codes(&l).len() == 11, "{a} {b} {k}");
}

#[test]
fn a_kind_goes_out_and_comes_back_by_its_name() {
    let l = lib();
    let k = stamps(&l);
    l.book(json!({ "titolo": "Gronchi rosa", "tipo_media": k }));
    l.book(json!({ "titolo": "Zelda", "tipo_media": "videogioco", "piattaforma": "Nintendo 64", "giocatori": "1", "classificazione_eta": "PEGI 12", "autori": [{ "nome": "Nintendo EAD" }] }));
    l.book(json!({ "titolo": "Saga #1", "tipo_media": "comic", "personaggi": "Alana, Marko", "arco": "Volume uno", "autori": [{ "nome": "Brian K. Vaughan", "ruolo": "sceneggiatore" }, { "nome": "Fiona Staples", "ruolo": "disegnatore" }, { "nome": "Fonografiks", "ruolo": "letterista" }] }));
    let csv = l.file("/api/export?formato=completo");
    assert!(String::from_utf8_lossy(&csv).contains("Francobollo"));
    // where the kind is not known the file says so, and nothing is made behind one's back
    let new = lib();
    let (s, v) = new.send("/api/import", &csv);
    assert_eq!((s, &v["tipi_ignoti"]), (200, &json!(["Francobollo"])));
    stamps(&new);
    let (_, v) = new.send("/api/import?esegui=1", &csv);
    assert_eq!((&v["nuovi"], &v["tipi_ignoti"]), (&json!(3), &json!([])), "{v}");
    let find = |t: &str| { let x = new.get(&format!("/api/books?q={t}"))["items"][0]["id"].clone(); new.get(&format!("/api/books/{x}")) };
    assert_eq!(find("Gronchi")["tipo_media"], k);
    let z = find("Zelda");
    assert_eq!((&z["tipo_media"], &z["piattaforma"], &z["giocatori"], &z["classificazione_eta"]), (&json!("videogioco"), &json!("Nintendo 64"), &json!("1"), &json!("PEGI 12")));
    let s = find("Marko");
    let role = |r: &str| s["autori"].as_array().unwrap().iter().find(|a| a["ruolo"] == r).map(|a| a["nome"].clone());
    assert_eq!((role("sceneggiatore"), role("disegnatore"), role("letterista"), &s["arco"]), (Some(json!("Brian K. Vaughan")), Some(json!("Fiona Staples")), Some(json!("Fonografiks")), &json!("Volume uno")));
    // the web knows five kinds and six roles: nobody is lost on the way
    let web = String::from_utf8(l.file("/api/export")).unwrap();
    assert!(!web.contains("fumetto") && !web.contains("videogioco") && !web.contains("sceneggiatore"));
    let row = web.lines().find(|r| r.contains("Saga")).unwrap();
    assert!(row.contains("Brian K. Vaughan") && row.contains("Fiona Staples;Fonografiks"), "{row}");
    // and LibraryThing has its own words
    let lt = l.file("/api/export?formato=librarything");
    let back = lib();
    back.send("/api/import?esegui=1", &lt);
    let x = back.get("/api/books?q=Saga")["items"][0].clone();
    assert!(x["autori"].as_array().unwrap().iter().any(|a| a["nome"] == "Brian K. Vaughan" && a["ruolo"] == "sceneggiatore"), "{x}");
}

#[test]
fn the_kinds_are_in_a_copy_and_a_file_of_others_cannot_break_them() {
    let l = lib();
    let k = stamps(&l);
    l.book(json!({ "titolo": "Gronchi rosa", "tipo_media": k }));
    let zip = l.file("/api/backup");
    let new = lib();
    assert_eq!(new.send("/api/restore", &zip).0, 200);
    assert_eq!(new.get("/api/books/1")["tipo_media"], k);
    // a kind that is not in the list, and one of the program that is missing
    {
        let c = Connection::open(l.1.join("biblioteca.db")).unwrap();
        c.execute_batch("PRAGMA foreign_keys = OFF; UPDATE libri SET tipo_media = 'fantasma'; DELETE FROM tipi WHERE codice = 'dvd'").unwrap();
    }
    let zip = l.file("/api/backup");
    let new = lib();
    assert_eq!(new.send("/api/restore", &zip).0, 200);
    assert_eq!(new.get("/api/books/1")["tipo_media"], "altro");
    assert!(codes(&new).contains(&"dvd".to_string()));
}

#[test]
fn a_comic_is_found_by_who_made_it_and_its_series_says_what_is_missing() {
    let l = lib();
    for n in [1, 2, 5] { l.book(json!({ "titolo": format!("Saga #{n}"), "tipo_media": "fumetto", "collana": "Saga", "numero_serie": n.to_string(), "collana_volumi": 6, "autori": [{ "nome": "Fiona Staples", "ruolo": "disegnatore" }, { "nome": "Tizia", "ruolo": "inchiostratore" }] })); }
    let s = l.get("/api/series")["items"][0]["id"].clone();
    let x = l.get(&format!("/api/series/{s}/inside"));
    assert_eq!((&x["volumi"], &x["mancano"]), (&json!(6), &json!([3, 4, 6])));
    let a = l.get("/api/authors?q=Staples")["items"][0]["id"].clone();
    assert_eq!(l.get(&format!("/api/books?autore={a}"))["total"], 3);
    // how many there are is told once: what somebody wrote by hand is not changed by a catalogue
    l.put(&format!("/api/series/{s}"), json!({ "volumi": 60 }));
    l.put("/api/books/1", json!({ "collana": "Saga", "collana_volumi": 6 }));
    assert_eq!(l.get(&format!("/api/series/{s}/inside"))["volumi"], 60);
    assert_eq!(l.no("PUT", "/api/books/1", json!({ "autori": [{ "nome": "X", "ruolo": "fotografo" }] })).0, 422);
}
