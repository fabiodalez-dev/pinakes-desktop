//! What the catalogues say beside what is written, and a text put in place of another.
mod common;
use common::*;
use serde_json::{json, Value};

fn row<'a>(v: &'a Value, k: &str) -> Option<&'a Value> { v["campi"].as_array().unwrap().iter().find(|c| c["campo"] == k) }

#[test]
fn each_difference_is_told_and_nothing_is_changed() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Titolo mio", "isbn13": "9788806219352", "autori": [{ "nome": "Qualcun Altro" }, { "nome": "Una Traduttrice", "ruolo": "traduttore" }], "private_comment": "mio" }));
    let was = l.get(&format!("/api/books/{id}"));
    let v = l.get(&format!("/api/books/{id}/compare"));
    let known = l.get("/api/lookup?isbn=9788806219352")["libro"].clone();
    assert_eq!((&row(&v, "titolo").unwrap()["ora"], &row(&v, "titolo").unwrap()["trovato"]), (&json!("Titolo mio"), &known["titolo"]));
    assert!(row(&v, "isbn13").is_none(), "the same code is no difference: {v}");
    let who = row(&v, "autori").unwrap();
    assert_eq!(who["trovato"][0]["nome"], known["autori"][0]["nome"]);
    if !known["autori"].as_array().unwrap().iter().any(|a| a["ruolo"] == "traduttore") {
        assert!(who["trovato"].as_array().unwrap().iter().any(|a| a["nome"] == "Una Traduttrice"), "who the catalogue does not speak of is not lost: {who}");
    }
    assert_eq!(l.get(&format!("/api/books/{id}")), was, "looking changes nothing");
    // accepting one is an ordinary save, and then it is no longer a difference
    let b = l.put(&format!("/api/books/{id}"), json!({ "titolo": row(&v, "titolo").unwrap()["trovato"], "autori": who["trovato"] }));
    assert_eq!((b["titolo"].clone(), b["private_comment"].as_str()), (known["titolo"].clone(), Some("mio")));
    let v = l.get(&format!("/api/books/{id}/compare"));
    assert!(row(&v, "titolo").is_none() && row(&v, "autori").is_none(), "{v}");
}
#[test]
fn everything_accepted_leaves_nothing_but_the_cover() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Titolo mio", "isbn13": "9788807900389" }));
    let v = l.get(&format!("/api/books/{id}/compare"));
    let all: serde_json::Map<String, Value> = v["campi"].as_array().unwrap().iter().filter(|c| c["campo"] != "copertina_url").map(|c| (c["campo"].as_str().unwrap().into(), c["trovato"].clone())).collect();
    assert!(all.len() > 3, "{v}");
    l.put(&format!("/api/books/{id}"), Value::Object(all));
    let left = l.get(&format!("/api/books/{id}/compare"));
    assert!(left["campi"].as_array().unwrap().iter().all(|c| c["campo"] == "copertina_url"), "{left}");
}
#[test]
fn an_item_nobody_knows_has_nothing_to_compare() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Quaderno di casa" }));
    assert_eq!(l.call("GET", &format!("/api/books/{id}/compare"), json!({})).0, 404);
}

// ---- find and replace -------------------------------------------------------
fn replace(l: &Lib, v: Value) -> Value { l.post("/api/books/replace", v) }
fn text(l: &Lib, id: i64, k: &str) -> Value { l.get(&format!("/api/books/{id}"))[k].clone() }

#[test]
fn a_trial_shows_every_change_and_keeps_none() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Il Gatto nero" })), l.book(json!({ "titolo": "gatto e topo" })));
    let other = l.book(json!({ "titolo": "Gattopardo" }));
    let v = replace(&l, json!({ "campo": "titolo", "cerca": "gatto", "metti": "cane", "parola": 1, "prova": 1 }));
    let mut seen: Vec<_> = v["cambiati"].as_array().unwrap().iter().map(|c| (c["id"].as_i64().unwrap(), c["prima"].as_str().unwrap(), c["dopo"].as_str().unwrap())).collect();
    seen.sort();
    assert_eq!(seen, [(a, "Il Gatto nero", "Il cane nero"), (b, "gatto e topo", "cane e topo")]);
    assert_eq!(text(&l, a, "titolo"), "Il Gatto nero");
    let copies = |l: &Lib| l.get("/api/copies")["items"].as_array().unwrap().iter().filter(|c| c.to_string().contains("modifica")).count();
    assert_eq!(copies(&l), 0, "a trial makes no copy");
    replace(&l, json!({ "campo": "titolo", "cerca": "gatto", "metti": "cane", "parola": 1, "ids": [b, other] }));
    assert_eq!([a, b, other].map(|i| text(&l, i, "titolo")), ["Il Gatto nero", "cane e topo", "Gattopardo"].map(|s| json!(s)));
    assert_eq!(copies(&l), 1);
    // the search follows the new words
    assert_eq!(l.get("/api/books?q=cane")["total"], 1);
}
#[test]
fn what_is_written_is_taken_as_it_is() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Prezzo (netto) $1", "parole_chiave": "storia, Roma antica, storia romana" }));
    replace(&l, json!({ "campo": "titolo", "cerca": "(netto) $1", "metti": "$0 \\1" }));
    assert_eq!(text(&l, id, "titolo"), "Prezzo $0 \\1");
    // a keyword taken away leaves no hole, one that is already there does not come twice
    replace(&l, json!({ "campo": "parole_chiave", "cerca": "Roma antica", "metti": "" }));
    assert_eq!(text(&l, id, "parole_chiave"), "storia, storia romana");
    replace(&l, json!({ "campo": "parole_chiave", "cerca": " romana", "metti": "", "maiuscole": 1 }));
    assert_eq!(text(&l, id, "parole_chiave"), "storia");
}
#[test]
fn a_change_that_cannot_be_made_is_told_and_the_others_go_on() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Vuoto" })), l.book(json!({ "titolo": "Vuoto a rendere" })));
    let v = replace(&l, json!({ "campo": "titolo", "cerca": "Vuoto", "metti": "" }));
    assert_eq!((v["errori"][0]["id"].as_i64(), v["cambiati"].as_array().unwrap().len()), (Some(a), 1));
    assert_eq!([a, b].map(|i| text(&l, i, "titolo")), [json!("Vuoto"), json!("a rendere")]);
}
#[test]
fn codes_votes_and_references_cannot_be_chosen() {
    let l = lib();
    let id = l.book(json!({ "titolo": "X", "isbn13": "9788806219352", "rating": 4 }));
    for k in ["isbn13", "isbn10", "ean", "issn", "rating", "genere_id", "collana_id", "posizione_id", "id", "copertina", "cerca", "stato_lettura", "titolo = titolo --"] {
        let (s, v) = l.call("POST", "/api/books/replace", json!({ "campo": k, "cerca": "9", "metti": "8" }));
        assert!(s == 422 && v["data"]["field"] == "campo", "{k}: {v}");
    }
    assert_eq!(l.call("POST", "/api/books/replace", json!({ "campo": "titolo", "cerca": "" })).0, 422);
    assert_eq!(text(&l, id, "isbn13"), "9788806219352");
}
#[test]
fn what_is_in_the_bin_is_left_alone() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Buttato" }));
    l.del(&format!("/api/books/{id}"));
    assert_eq!(replace(&l, json!({ "campo": "titolo", "cerca": "Buttato", "metti": "Y" }))["cambiati"], json!([]));
}
#[test]
fn a_field_made_at_home_can_be_chosen_if_it_holds_words() {
    let l = lib();
    let of = |n: &str, k: &str| l.post("/api/fields", json!({ "nome": n, "tipo": k }))["id"].as_i64().unwrap().to_string();
    let (words, number) = (of("Bottega", "testo"), of("Spessore", "numero"));
    let a = l.book(json!({ "titolo": "A", "personaggi": "Ada, Bice", "campi": { &words: "Rossi, Roma", &number: 12 } }));
    let b = l.book(json!({ "titolo": "B", "campi": { &words: "Rossi, Milano" } }));
    let v = replace(&l, json!({ "campo": format!("campo_{words}"), "cerca": "Rossi", "metti": "Verdi", "prova": 1 }));
    assert_eq!(v["cambiati"].as_array().unwrap().len(), 2, "{v}");
    assert_eq!(text(&l, a, "campi")[&words], "Rossi, Roma");
    replace(&l, json!({ "campo": format!("campo_{words}"), "cerca": "Rossi", "metti": "Verdi", "ids": [a] }));
    assert_eq!((&text(&l, a, "campi")[&words], &text(&l, a, "campi")[&number], &text(&l, b, "campi")[&words]), (&json!("Verdi, Roma"), &json!(12), &json!("Rossi, Milano")));
    replace(&l, json!({ "campo": "personaggi", "cerca": "Bice", "metti": "Bea" }));
    assert_eq!(text(&l, a, "personaggi"), "Ada, Bea");
    for k in [format!("campo_{number}"), "campo_999".into(), "campo_1; DROP".into()] { assert_eq!(l.call("POST", "/api/books/replace", json!({ "campo": k, "cerca": "1", "metti": "2" })).0, 422, "{k}"); }
}
