//! A search that forgives: what is written almost like the words looked for.
mod common;
use common::*;
use serde_json::{json, Value};

fn near(l: &Lib, q: &str) -> (Vec<String>, Vec<String>) {
    let v = l.get(&format!("/api/books/near?{}", url::form_urlencoded::Serializer::new(String::new()).append_pair("q", q).finish()));
    let all = |k: &str, f: &str| v[k].as_array().unwrap().iter().map(|x: &Value| x[f].as_str().unwrap().to_string()).collect();
    (all("items", "titolo"), all("autori", "nome"))
}
fn shelf() -> Lib {
    let l = lib();
    for (t, a) in [("Il nome della rosa", "Umberto Eco"), ("Le città invisibili", "Italo Calvino"), ("Il barone rampante", "Italo Calvino"), ("Delitto e castigo", "Fëdor Dostoevskij"), ("Cent'anni di solitudine", "Gabriel García Márquez"), ("La rosa", "Anna Neri")] {
        l.book(json!({ "titolo": t, "autori": [{ "nome": a }] }));
    }
    l
}

#[test]
fn a_slip_of_the_fingers_still_finds_the_title() {
    let l = shelf();
    for (q, want) in [("il nome dela rossa", "Il nome della rosa"), ("li nome della rosa", "Il nome della rosa"), ("citta invisibli", "Le città invisibili"), ("dostoyevski castigo", "Delitto e castigo"), ("sollitudine marques", "Cent'anni di solitudine"), ("barnoe", "Il barone rampante")] {
        assert_eq!(near(&l, q).0.first().map(String::as_str), Some(want), "{q}");
    }
    // the nearest first
    l.book(json!({ "titolo": "Calvario", "autori": [{ "nome": "Zeno Calvi" }] }));
    assert_eq!(near(&l, "calvinoo").0[..2], ["Il barone rampante", "Le città invisibili"]);
    let (items, authors) = near(&l, "clavino");
    assert_eq!((items.len(), authors), (2, vec!["Italo Calvino".to_string()]));
}

#[test]
fn it_offers_nothing_that_was_found_or_not_asked_for() {
    let l = shelf();
    // written right: what is found is not repeated
    assert_eq!(near(&l, "invisibili"), (vec![], vec![]));
    for q in ["", "ec", "\"il nome della rossa\"", "«calvnio»", "9788845292614", "LIB-000123", "zzzzzzzz", "\u{301}\u{301}", &"rossa".repeat(4000), &"rossa ".repeat(4000)] {
        let _ = near(&l, q);
    }
    for q in ["", "\"calvnio\"", "“calvnio”", "9788845292614", "zzzzzzzz"] { assert_eq!(near(&l, q), (vec![], vec![]), "{q}"); }
    // a word or a number written right is not a slip for another one
    for t in ["Faro uno", "Faro due", "Faro tre", "Annali 1984", "Annali 1985"] { l.book(json!({ "titolo": t })); }
    for q in ["faro uno", "faro tre", "annali 1984", "annali 1986"] { assert_eq!(near(&l, q), (vec![], vec![]), "{q}"); }
    assert_eq!(near(&l, "anali 1984").0, ["Annali 1984"]);
    // the other filters still hold, and the bin is shut
    let id = l.get("/api/books?q=barone")["items"][0]["id"].clone();
    assert_eq!(l.get("/api/books/near?q=calvnio&media=disco")["items"], json!([]));
    l.del(&format!("/api/books/{id}"));
    assert_eq!(near(&l, "barnoe").0, Vec::<String>::new());
    let v = l.get("/api/books/near?q=calvnio");
    assert_eq!((v["items"].as_array().unwrap().len(), &v["autori"][0]["n"]), (1, &json!(1)));
}

#[test]
fn with_plenty_of_results_nobody_is_corrected() {
    let l = shelf();
    for i in 0..6 { l.book(json!({ "titolo": format!("Rossa {i}") })); }
    assert_eq!(near(&l, "rossa"), (vec![], vec![]));
}

/// Five found are still few: what is near is offered, without the five. One more, and nothing is.
#[test]
fn five_found_are_few_and_the_near_ones_come_without_them() {
    let l = shelf();
    for i in 0..5 { l.book(json!({ "titolo": format!("Rossa {i}") })); }
    assert_eq!(l.get("/api/books?q=rossa")["total"], 5);
    assert_eq!(near(&l, "rossa").0, ["Il nome della rosa", "La rosa"]);
    // the other filters count the found ones too
    l.book(json!({ "titolo": "Rossa in disco", "tipo_media": "disco" }));
    assert_eq!(near(&l, "rossa"), (vec![], vec![]));
    assert_eq!(l.get("/api/books/near?q=rossa&media=libro")["items"].as_array().unwrap().len(), 2);
}
