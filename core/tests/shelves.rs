//! What people bring from the sites where they kept their readings, and the check for a newer version.
mod common;
use common::*;
use pinakes_core::{scrape::{Fetch, Key, Page}, App};
use serde_json::{json, Value};

fn one(l: &Lib, q: &str) -> Value { let id = l.get(&format!("/api/books?q={q}"))["items"][0]["id"].clone(); l.get(&format!("/api/books/{id}")) }

const GOODREADS: &str = "Book Id,Title,Author,Author l-f,Additional Authors,ISBN,ISBN13,My Rating,Average Rating,Publisher,Binding,Number of Pages,Year Published,Original Publication Year,Date Read,Date Added,Bookshelves,Bookshelves with positions,Exclusive Shelf,My Review,Spoiler,Private Notes,Read Count,Owned Copies
44767458,\"Dune (Dune, #1)\",Frank Herbert,\"Herbert, Frank\",\"Ada Neri, Bob Rossi\",\"=\"\"059309932X\"\"\",\"=\"\"9780593099322\"\"\",5,4.27,Ace,Paperback,658,2019,1965,2024/03/15,2024/01/02,\"fantascienza, preferiti\",\"fantascienza (#3), preferiti (#1)\",read,\"Bello.<br/>Molto &amp; poi molto.\",,prestato da Lia,1,1
5107,The Catcher in the Rye,J.D. Salinger,\"Salinger, J.D.\",,\"=\"\"\"\"\",\"=\"\"\"\"\",0,3.80,Little Brown,Mass Market Paperback,277,,1951,,2024/01/03,to-read,to-read (#8),to-read,,,,0,0
99,In mezzo,Anna Verdi,\"Verdi, Anna\",,\"=\"\"\"\"\",\"=\"\"\"\"\",0,3.10,,,,,,,2024/01/04,currently-reading,currently-reading (#1),currently-reading,,,,1,0
";

#[test]
fn a_goodreads_file_keeps_votes_shelves_and_notes() {
    let l = lib();
    let (s, r) = l.send("/api/import?esegui=1", GOODREADS.as_bytes());
    assert!(s == 200 && r["errori"] == json!([]), "{r}");
    let b = one(&l, "dune");
    let want = json!({ "titolo": "Dune", "collana": "Dune", "numero_serie": "1", "isbn10": "059309932X", "isbn13": "9780593099322", "rating": 5, "numero_pagine": 658, "anno_pubblicazione": 2019,
        "date_read": "2024-03-15", "stato_lettura": "letto", "private_comment": "prestato da Lia", "formato": "Paperback" });
    for (k, v) in want.as_object().unwrap() { assert_eq!(&b[k], v, "{k}"); }
    assert_eq!(b["parole_chiave"], "fantascienza, preferiti", "its own shelves, not the state");
    assert!(b["review"].as_str().unwrap().contains("Molto & poi molto.") && !b["review"].as_str().unwrap().contains('<'), "{}", b["review"]);
    let who: Vec<_> = b["autori"].as_array().unwrap().iter().map(|a| (a["nome"].as_str().unwrap(), a["ruolo"].as_str().unwrap())).collect();
    assert_eq!(who, [("Frank Herbert", "principale"), ("Ada Neri", "co-autore"), ("Bob Rossi", "co-autore")]);
    assert_eq!(l.get(&format!("/api/books/{}/diary", b["id"]))["letture"][0]["fine"], "2024-03-15");
    let c = one(&l, "catcher");
    assert!(c["rating"].is_null() && c["anno_pubblicazione"] == 1951 && c["stato_lettura"] == "da_leggere" && c["isbn13"].is_null(), "{c}");
    assert_eq!(one(&l, "mezzo")["stato_lettura"], "in_lettura");
    // the same file again changes nothing
    assert_eq!(l.send("/api/import?esegui=1", GOODREADS.as_bytes()).1["nuovi"], 0);
}

#[test]
fn a_storygraph_file_is_understood() {
    let l = lib();
    let f = "Title,Authors,Contributors,ISBN/UID,Format,Read Status,Date Added,Last Date Read,Dates Read,Read Count,Moods,Pace,Star Rating,Review,Content Warnings,Tags,Owned?
Il barone rampante,Italo Calvino,,9788804668237,paperback,read,2023/01/01,2023/02/10,2023/02/01-2023/02/10,1,reflective,slow,4.5,<div>Sugli alberi</div>,,\"classici, italia\",Yes
Lasciato lì,Anna Verdi,,,digital,did-not-finish,2023/01/01,,,0,,,,,,,No
";
    let (s, r) = l.send("/api/import?esegui=1", f.as_bytes());
    assert!(s == 200 && r["errori"] == json!([]), "{r}");
    let b = one(&l, "barone");
    assert!(b["rating"] == 4.5 && b["date_read"] == "2023-02-10" && b["parole_chiave"] == "classici, italia" && b["isbn13"] == "9788804668237" && b["review"] == "Sugli alberi", "{b}");
    assert_eq!(one(&l, "lasciato")["stato_lettura"], "abbandonato");
}

struct Hub(u16, &'static str);
impl Fetch for Hub {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        assert!(url.starts_with("https://api.github.com/repos/fabiodalez-dev/pinakes-desktop/") && key.is_none());
        if self.0 == 0 { Err("down".into()) } else { Ok(Page { status: self.0, bytes: self.1.into() }) }
    }
}
#[test]
fn a_newer_version_is_told_from_an_older_one() {
    let ask = |s: u16, b: &'static str| {
        let d = tempfile::tempdir().unwrap();
        let app = App::with(d.path(), Box::new(Hub(s, b))).unwrap();
        match app.handle(pinakes_core::Req::new("GET", "/api/update", vec![])) { pinakes_core::Reply::Json(s, v) => (s, v), _ => unreachable!() }
    };
    let v = ask(200, r#"{"tag_name":"v99.0.0"}"#).1;
    assert!(v["nuova"] == true && v["ultima"] == "99.0.0", "{v}");
    assert_eq!(ask(200, r#"{"tag_name":"v0.0.9"}"#).1["nuova"], false);
    // not published where everybody can see it: that is no news, not an error
    let v = ask(404, "{}");
    assert!(v.0 == 200 && v.1["ultima"].is_null() && v.1["nuova"] == false, "{v:?}");
    assert_eq!(ask(0, "").0, 502);
}
