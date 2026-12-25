//! Ten thousand items: nothing a person does every day may keep them waiting.
//! The limits are wide, ten times what this takes on a laptop: they catch a cost that grows with the
//! square of the library, not a busy computer.
mod common;
use common::*;
use serde_json::json;
use std::time::Instant;

const BOOKS: usize = 10_000;

fn sheet(what: &str) -> String {
    let mut s = String::from("titolo;autori;editore;collana;genere;scaffale;mensola;anno_pubblicazione;numero_pagine;stato_lettura;parole_chiave;descrizione\n");
    for i in 0..BOOKS {
        s += &format!("{what} {i} di prova;Nome{} Cognome{};Editrice {} & Figli;Collana {};Genere {};Scaffale {};{};{};{};{};parola{}, tema{};{}\n",
            i % 4000, i % 4000, i % 1500, i % 300, i % 40, i % 25, i % 6, 1900 + i % 120, 100 + i % 700, ["letto", "da leggere", "in lettura"][i % 3], i % 500, i % 90,
            "Una descrizione di lunghezza comune, con parole che si ripetono in ogni scheda. ".repeat(5));
    }
    s
}

#[test]
fn ten_thousand_items_answer_at_once() {
    let l = lib();
    let mut slow = vec![];
    let mut time = |what: &str, most: u128, f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        let ms = t.elapsed().as_millis();
        println!("{what:32} {ms:6} ms (at most {most})");
        if ms > most { slow.push(format!("{what}: {ms} ms, at most {most}")); }
    };
    let csv = sheet("Libro");
    time("import, preview", 60_000, &mut || { assert_eq!(l.send("/api/import", csv.as_bytes()).1["nuovi"], BOOKS); });
    time("import", 60_000, &mut || { assert_eq!(l.send("/api/import?esegui=1", csv.as_bytes()).1["nuovi"], BOOKS); });
    time("import again", 60_000, &mut || { assert_eq!(l.send("/api/import?esegui=1", csv.as_bytes()).1["aggiornati"], BOOKS); });
    for (what, p) in [
        ("first page", "/api/books"), ("last page", "/api/books?page=208"), ("search, one word", "/api/books?q=prova"), ("search, exact", "/api/books?q=%22cognome12%22"), ("search, nothing", "/api/books?q=zzzz"),
        ("by author", "/api/books?sort=autore"), ("by place", "/api/books?sort=posizione"), ("by series", "/api/books?sort=collana"), ("a genre", "/api/books?genere=1"),
        ("overview", "/api/overview"), ("overview, filtered", "/api/overview?q=prova&stato=letto"), ("figures", "/api/stats"), ("options", "/api/options"),
        ("authors", "/api/authors"), ("authors, suggested", "/api/authors?q=cognome1&solo=nome"), ("publishers", "/api/publishers"), ("publishers, suggested", "/api/publishers?q=edit&solo=nome"),
        ("series", "/api/series"), ("genres", "/api/genres"), ("shelves", "/api/shelves"), ("incomplete", "/api/books/incomplete"),
    ] {
        time(what, 3_000, &mut || { l.get(p); });
    }
    time("a new book", 1_500, &mut || { l.book(json!({ "titolo": "Nuovo", "autori": [{ "nome": "Nome1 Cognome1", "ruolo": "principale" }], "editori": ["Editrice 7 & Figli"] })); });
    time("a change", 1_500, &mut || { l.put("/api/books/5000", json!({ "stato_lettura": "letto" })); });
    let ids: Vec<i64> = (1..=2000).collect();
    time("2,000 at once", 30_000, &mut || { assert_eq!(l.post("/api/books/bulk", json!({ "ids": ids, "set": { "lingua": "Italiano" } }))["fatti"], 2000); });
    time("export", 30_000, &mut || { l.file("/api/export"); });
    time("another language", 30_000, &mut || { l.put("/api/settings", json!({ "lingua": "da" })); });
    time("a copy", 10_000, &mut || { l.send("/api/import?esegui=1", b"titolo\nUltimo\n"); });
    time("open again", 5_000, &mut || { pinakes_core::App::open(&l.1).unwrap(); });
    assert!(slow.is_empty(), "{slow:#?}");
}
