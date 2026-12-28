//! The lists and the figures, letter by letter: a query made faster answers what it answered before.
//! `fixtures/answers.json` was written by the queries of 0.6.1, on the library of version 9 with a few rows more.
//! After a change that is meant to show, write it again with `PINAKES_WRITE_ANSWERS=1` and read the difference.
mod common;
use common::*;
use pinakes_core::{scrape::Recorded, App};
use rusqlite::Connection;
use serde_json::{json, Map, Value};

/// The library of version 9, opened by this one, with what its rows do not have: a lost copy, a translator, a title
/// with two publishers, a number said twice, a wish and a discarded item inside a series and a place.
fn library(n: u8) -> Lib {
    let dir = std::env::temp_dir().join(format!("pinakes-test-{}-risposte-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(fixtures().join("library-schema-9.db"), dir.join("biblioteca.db")).unwrap();
    let l = Lib(App::with(&dir, Box::new(Recorded(fixtures()))).unwrap(), dir);
    let (alta, bassa, scatola) = (7, 8, 9);
    let under = l.get("/api/genres")["items"].as_array().unwrap().iter().filter(|g| g["parent_id"] == 1).filter_map(|g| g["id"].as_i64()).min().unwrap();
    let inside = l.book(json!({ "titolo": "Dentro gli struzzi", "sottotitolo": "Esercizi", "collana_id": 5, "numero_serie": "1", "autori": [{ "nome": "Raymond Queneau" }, { "nome": "Italo Calvino", "ruolo": "traduttore" }], "editori": ["Einaudi", "Mondadori"],
        "lingua": "Italiano, Francese", "prezzo": "12,50", "value": 20, "posizione_id": bassa, "data_acquisizione": "2024-05-06", "classificazione_dewey": "843.91", "anno_pubblicazione": 1947, "genere_id": under, "numero_pagine": 210 }));
    l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1, "collana_id": 3, "numero_serie": "3", "autori": [{ "nome": "Umberto Eco" }] }));
    l.book(json!({ "titolo": "Senilità", "collana_id": 4, "numero_serie": "2", "autori": [{ "nome": "Italo Svevo" }], "posizione_id": scatola, "stato_lettura": "letto", "rating": 3.5, "anno_pubblicazione": 1898, "lingua": "Italiano", "data_acquisizione": "2025-10-02", "prezzo": 7, "preferito": 1 }));
    l.book(json!({ "titolo": "Opere, volumi quinto e sesto", "collana_id": 2, "numero_serie": "5-6" }));
    l.book(json!({ "titolo": "Un fuori numero", "collana_id": 2, "numero_serie": "II bis", "data_acquisizione": "2025-01-31", "prezzo": "0,10" }));
    let gone = l.book(json!({ "titolo": "Buttato dalla scatola", "collana_id": 4, "numero_serie": "9", "posizione_id": scatola, "autori": [{ "nome": "Elsa Morante" }], "genere_id": under }));
    l.del(&format!("/api/books/{gone}"));
    l.book(json!({ "titolo": "Kind of Blue", "tipo_media": "disco", "autori": [{ "nome": "Miles Davis" }], "anno_pubblicazione": 1959, "posizione_id": alta, "data_acquisizione": "2025-10-30", "prezzo": "0,20" }));
    l.put("/api/authors/7", json!({ "pseudonimo": "KJ" }));
    // the copies: one more that says its price, one without, one that was lost
    l.post(&format!("/api/books/{inside}/exemplars"), json!({ "posizione_id": scatola, "prezzo": "3,30" }));
    l.post(&format!("/api/books/{inside}/exemplars"), json!({ "posizione_id": alta }));
    let lost = l.post("/api/books/12/exemplars", json!({ "posizione_id": bassa, "condizione": "Buono", "prezzo": "4,00" }))["id"].clone();
    l.put(&format!("/api/exemplars/{lost}"), json!({ "stato": "persa" }));
    l.put("/api/books/2", json!({ "altre_collane": [{ "id": 5, "numero_serie": "3" }] }));
    // nothing here says the hour it was written at
    let c = Connection::open(l.1.join("biblioteca.db")).unwrap();
    let dated: Vec<(String, String)> = c.prepare("SELECT m.name, i.name FROM sqlite_master m JOIN pragma_table_info(m.name) i WHERE m.type = 'table' AND i.name IN ('created_at', 'updated_at', 'deleted_at')").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
    for (t, k) in dated { c.execute(&format!("UPDATE \"{t}\" SET \"{k}\" = '2026-12-28 12:00:00' WHERE \"{k}\" IS NOT NULL"), []).unwrap(); }
    l
}

/// Of a list of items only who is in it and in which order, unless all of it was asked for.
fn answer(l: &Lib, at: &str) -> Value {
    let v = l.get(&format!("/api{}", at.trim_end_matches(" tutto")));
    if !at.starts_with("/books?") || at.ends_with(" tutto") { return v; }
    json!({ "total": v["total"], "ids": v["items"].as_array().unwrap().iter().map(|b| b["id"].clone()).collect::<Vec<_>>() })
}

#[test]
fn a_faster_query_answers_letter_by_letter_as_before() {
    let l = library(1);
    let mut at: Vec<String> = ["/books?desiderata=0&sort=titolo&per=5&page=2 tutto", "/books?desiderata=1 tutto", "/books?cestino=1&sort=titolo tutto", "/books?desiderata=0&per=3 tutto", "/books?desiderata=0", "/books?desiderata=", "/books?desiderata=casa&sort=autore",
        "/books/near?q=gatopardo", "/books/near?q=calvnio", "/books/near?q=struzi+dentro&media=libro", "/books/near?q=senilita+svevo", "/books/near?q=zzzz", "/books/near?q=calvino", "/books/near?q=einaudi", "/books/near?q=barone", "/books/near?q=italiano", "/books/near?q=rosa+nome", "/books/near?q=citta&media=libro", "/books/near?q=umberto&desiderata=1", "/books?q=calvino", "/books?q=einaudi", "/books?q=barone", "/books?q=italiano", "/books?q=umberto&desiderata=1",
        "/series/tree", "/series/tree?tutte=1", "/series", "/series?q=str", "/shelves", "/shelves?q=sala", "/genres", "/authors", "/authors?solo=nome", "/authors?q=cal", "/publishers", "/collections",
        "/overview", "/overview?media=libro", "/overview?stato=letto", "/overview?posizione=4", "/overview?genere=1", "/overview?lingua=Italiano", "/overview?q=il", "/overview?collana=2", "/overview?anno_da=1950&anno_a=1959", "/overview?pubblici=1", "/overview?media=disco&stato=letto&lingua=Italiano",
        "/overview/autore", "/overview/collana", "/overview/genere", "/overview/editore", "/overview/tag", "/overview/raccolta", "/overview/collana?media=libro",
        "/stats/collection", "/stats/collection?media=libro", "/stats/collection?entrati_da=2025-01-01&entrati_a=2025-12-31", "/stats/collection?media=vinile", "/stats?anno=2026", "/stats?anno=2025"].map(String::from).into();
    for i in 1..=6 { at.extend([format!("/series/{i}"), format!("/series/{i}/inside"), format!("/books?desiderata=0&collana={i}&sort=collana"), format!("/books?collana={i}&sort=collana&dir=desc")]); }
    for i in 1..=9 { at.extend([format!("/shelves/{i}"), format!("/books?desiderata=0&posizione={i}&sort=posizione"), format!("/books?posto={i}&sort=titolo")]); }
    for sort in ["titolo", "autore", "anno", "voto", "imdb", "letto", "collana", "posizione", "primi", "raccolta&raccolta=1", "campo_1"] {
        for more in ["", "&dir=desc", "&desiderata=0", "&desiderata=0&dir=desc", "&desiderata=0&per=4&page=3", "&desiderata=0&dir=desc&per=4&page=2", "&desiderata=0&q=il", "&desiderata=0&autore=1", "&desiderata=0&media=libro&stato=letto", "&cestino=1"] { at.push(format!("/books?sort={sort}{more}")); }
    }
    let now: Map<String, Value> = at.iter().map(|a| (a.clone(), answer(&l, a))).collect();
    let file = fixtures().join("answers.json");
    if std::env::var("PINAKES_WRITE_ANSWERS").is_ok() { std::fs::write(&file, serde_json::to_string_pretty(&now).unwrap() + "\n").unwrap(); }
    let then: Map<String, Value> = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(then.keys().collect::<Vec<_>>(), now.keys().collect::<Vec<_>>());
    // as text: the order of the names is part of an answer
    for (a, v) in &now { assert_eq!(then[a].to_string(), v.to_string(), "{a}"); }
}

/// The lists count for every name at once what the page of one name counts by itself: for who keeps the library
/// and for somebody else of the house, who has read other things. (Who sees only a part: the test in catalog.rs.)
#[test]
fn the_number_beside_a_name_is_the_one_its_own_page_says() {
    let l = library(2);
    let lia = l.post("/api/readers", json!({ "nome": "Lia" }))["id"].clone();
    let mut read = vec![];
    for who in [Value::Null, lia] {
        l.put("/api/readers/now", json!({ "id": who }));
        if !who.is_null() { l.put("/api/books/3", json!({ "stato_lettura": "letto" })); }
        for kind in ["authors", "publishers", "series", "shelves", "genres"] {
            let all = l.get(&format!("/api/{kind}"))["items"].clone();
            assert!(all.as_array().unwrap().iter().any(|x| x["libri"] != x["in_casa"]) || !["authors", "series"].contains(&kind), "{kind}: a wish is counted somewhere");
            for x in all.as_array().unwrap() {
                let one = l.get(&format!("/api/{kind}/{}", x["id"]));
                assert_eq!((&x["libri"], &x["in_casa"]), (&one["libri"], &one["in_casa"]), "{who} {kind} {}", x["nome"]);
            }
        }
        for x in l.get("/api/series/tree?tutte=1")["items"].as_array().unwrap() {
            let one = l.get(&format!("/api/series/{}/inside", x["id"]));
            for k in ["libri", "in_casa", "finiti", "stima", "stima_fino_a", "numeri_stimati", "ultimo_numero", "mancano_n", "numeri", "presenti", "titoli_mancanti", "parziale"] { assert_eq!(x[k], one[k], "{who} {} {k}", x["nome"]); }
            // the faces are items of the series or of the ones inside it, never more than it holds
            assert_eq!(x["facce"].as_array().unwrap().len() as i64, x["libri"].as_i64().unwrap().min(4), "{who} {}", x["nome"]);
            if x["id"] == 4 { read.push(x["finiti"].clone()); }
        }
    }
    assert_eq!(read, [json!(4), json!(1)], "each one has read what they have read");
}
