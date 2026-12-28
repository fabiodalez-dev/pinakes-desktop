//! What a whole copy of the library carries to another computer: everything the pages say, said the same there.
mod common;
use common::*;
use serde_json::{json, Value};

/// The library as it is after its copy was opened on another computer.
fn moved(l: &Lib) -> Lib {
    let there = lib();
    assert_eq!(there.send("/api/restore", &l.file("/api/backup")).0, 200);
    there
}
/// These addresses answer the same here and there.
fn same(l: &Lib, there: &Lib, paths: &[String]) {
    for p in paths { let (a, b) = (l.get(p), there.get(p)); assert_eq!(a, b, "{p}"); }
}
fn s(l: &[&str]) -> Vec<String> { l.iter().map(|x| x.to_string()).collect() }
fn rose(l: &Lib) -> i64 { l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "anno_pubblicazione": 1980, "numero_pagine": 500, "prezzo": 12 })) }

#[test]
fn what_left_is_carried_and_can_still_come_back() {
    let l = lib();
    let (a, b) = (rose(&l), l.book(json!({ "titolo": "Due copie", "copie_totali": 2 })));
    l.post(&format!("/api/books/{a}/leave"), json!({ "motivo": "venduto", "giorno": "2024-03-03", "a_chi": "Marta", "prezzo": 5 }));
    l.post(&format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "giorno": "2024-04-04" }));
    let there = moved(&l);
    same(&l, &there, &s(&["/api/left", "/api/stats/left", "/api/books"]));
    there.del(&format!("/api/books/{a}/leave"));
    assert_eq!(there.get(&format!("/api/books/{a}"))["titolo"], "Il nome della rosa");
}

#[test]
fn a_move_goes_on_on_the_other_computer() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "nome": "Studio", "tipo": "stanza" }))["id"].clone();
    let b = l.book(json!({ "titolo": "In scatola", "posizione_id": shelf }));
    let t = l.post("/api/moving", json!({ "nome": "Casa nuova" }))["id"].clone();
    let x = l.post(&format!("/api/moving/{t}/boxes"), json!({ "destinazione": "cucina" }))["id"].clone();
    l.post(&format!("/api/moving/boxes/{x}/pack"), json!({ "codice": format!("LIB-{b:06}") }));
    let there = moved(&l);
    same(&l, &there, &[format!("/api/moving/boxes/{x}"), "/api/moving".into(), "/api/shelves".into()]);
    // and what was packed goes back where it was taken from
    let v = there.get(&format!("/api/moving/boxes/{x}"))["voci"][0]["id"].clone();
    assert_eq!(there.post("/api/moving/back", json!({ "voci": [v] }))["rimessi"], 1);
    assert_eq!(there.get(&format!("/api/books/{b}"))["posizione"], "Studio");
}

#[test]
fn an_order_is_still_on_its_way() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1, "prezzo": 20 }));
    l.put(&format!("/api/books/{w}/order"), json!({ "acquisto": "in_arrivo", "ordinato_il": "2024-01-02", "atteso_il": "2024-01-20", "nota_ordine": "Copia firmata", "from_where": "Libreria del corso" }));
    let there = moved(&l);
    same(&l, &there, &[format!("/api/books/{w}/order"), "/api/orders".into()]);
    assert!(there.get("/api/orders")["in_ritardo"] == 1 && there.get("/api/orders")["negozi"] == json!(["Libreria del corso"]));
}

#[test]
fn the_history_of_an_item_is_carried_and_a_change_can_still_be_put_back() {
    let l = lib();
    let a = rose(&l);
    let g = l.put(&format!("/api/books/{a}"), json!({ "editori": ["Fabbri"], "anno_pubblicazione": 1996 }))["gruppo"].clone();
    let there = moved(&l);
    same(&l, &there, &[format!("/api/books/{a}/history")]);
    there.post(&format!("/api/books/{a}/history/group/{g}/restore"), Value::Null);
    let b = there.get(&format!("/api/books/{a}"));
    assert!(b["editori"][0]["nome"] == "Bompiani" && b["anno_pubblicazione"] == 1980, "{b}");
}

#[test]
fn the_editions_of_a_work_are_still_together() {
    let l = lib();
    let (a, b) = (rose(&l), l.book(json!({ "titolo": "Nome della rosa", "autori": [{ "nome": "Eco, Umberto" }], "anno_pubblicazione": 2010 })));
    let there = moved(&l);
    same(&l, &there, &[format!("/api/books/{a}/editions"), format!("/api/books/{b}/editions")]);
    assert_eq!(there.get(&format!("/api/books/{a}/editions"))["items"][0]["id"], b);
}

#[test]
fn what_was_meant_to_be_spent_and_what_was_spent_are_the_same() {
    let l = lib();
    l.put("/api/settings", json!({ "budget_mese": "50", "budget_anno": "400" }));
    let a = rose(&l);
    l.put(&format!("/api/books/{a}"), json!({ "data_acquisizione": "2024-05-05", "from_where": "Libreria del corso" }));
    let there = moved(&l);
    same(&l, &there, &s(&["/api/stats/budget?anno=2024"]));
    let v = there.get("/api/stats/budget?anno=2024");
    assert!(v["budget_mese"] == 50.0 && v["budget_anno"] == 400.0 && v["totali"]["speso"] == 12.0, "{v}");
}

#[test]
fn who_was_followed_is_followed() {
    let l = lib();
    let a = rose(&l);
    let eco = l.get(&format!("/api/books/{a}"))["autori"][0]["id"].clone();
    l.post("/api/releases/follow", json!({ "autore_id": eco }));
    let there = moved(&l);
    let who = |l: &Lib| l.get("/api/releases")["seguiti"].as_array().unwrap().iter().map(|x| x["autore_id"].clone()).collect::<Vec<_>>();
    assert_eq!((who(&l), who(&there)), (vec![eco.clone()], vec![eco]));
}

#[test]
fn the_reading_of_every_day_is_carried_with_its_goal() {
    let l = lib();
    let a = rose(&l);
    for (day, pages) in [("2024-05-01", 20), ("2024-05-02", 35), ("2024-05-03", 5)] { l.post(&format!("/api/books/{a}/sessions"), json!({ "giorno": day, "pagine": pages, "minuti": pages })); }
    l.put("/api/reading/habit", json!({ "quanto": 20, "unita": "pagine" }));
    l.put("/api/goal/2024", json!({ "libri": 12 }));
    let there = moved(&l);
    same(&l, &there, &s(&["/api/reading/habit", "/api/sessions", "/api/stats", "/api/stats/reading?anno=2024"]));
    assert!(there.get("/api/reading/habit")["meta"]["quanto"] == 20 && there.get("/api/sessions")["pagine"] == 60);
}

#[test]
fn a_diary_is_carried_with_its_readings_its_notes_and_its_quotations() {
    let l = lib();
    let a = rose(&l);
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2023-01-01", "fine": "2023-01-20" }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Stat rosa pristina nomine", "citazione": 1, "pagina": "503" }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Da rileggere" }));
    let there = moved(&l);
    same(&l, &there, &[format!("/api/books/{a}/diary")]);
    let d = there.get(&format!("/api/books/{a}/diary"));
    assert!(d["appunti"].as_array().unwrap().len() == 2 && d["letture"].as_array().unwrap().len() == 1, "{d}");
}

#[test]
fn a_collection_that_fills_itself_still_finds_the_same() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "nome": "Studio", "tipo": "stanza" }))["id"].as_i64().unwrap();
    for t in ["Uno", "Due"] { l.book(json!({ "titolo": t, "posizione_id": shelf })); }
    rose(&l);
    let r = l.post("/api/collections", json!({ "nome": "Nello studio", "regole": format!("posizione={shelf}&sort=titolo") }))["id"].clone();
    let there = moved(&l);
    same(&l, &there, &[format!("/api/collections/{r}"), "/api/collections".into()]);
    assert_eq!(there.titles(&format!("/api/books?raccolta={r}&sort=titolo")), ["Due", "Uno"]);
}

#[test]
fn a_loan_is_carried_with_who_has_it_and_its_renewals() {
    let l = lib();
    let a = rose(&l);
    let loan = l.post("/api/loans", json!({ "libro_id": a, "persona": "Marta", "data_prestito": "2024-01-01", "data_scadenza": "2024-01-31" }))["id"].clone();
    l.put(&format!("/api/loans/{loan}"), json!({ "data_scadenza": "2024-03-01" }));
    let there = moved(&l);
    same(&l, &there, &s(&["/api/loans?stato=tutti", "/api/people", "/api/stats/loans"]));
    there.post(&format!("/api/loans/{loan}/return"), json!({ "data": "2024-02-20" }));
    assert_eq!(there.get("/api/stats/loans")["totali"]["aperti"], 0);
}

#[test]
fn what_is_kept_from_somebody_stays_kept() {
    let l = lib();
    let a = rose(&l);
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    l.put(&format!("/api/books/{a}/hidden"), json!({ "lettori": [anna] }));
    let there = moved(&l);
    let kept = |l: &Lib| l.get(&format!("/api/books/{a}/hidden"))["items"].as_array().unwrap().iter().map(|x| (x["nome"].clone(), x["nascosto"].clone())).collect::<Vec<_>>();
    assert_eq!(kept(&there), [(json!("Anna"), json!(1))]);
    assert_eq!(kept(&l), kept(&there));
}

#[test]
fn a_copy_of_the_copy_is_the_same_library() {
    let l = lib();
    let a = rose(&l);
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Una nota" }));
    l.put(&format!("/api/books/{a}"), json!({ "edizione": "Terza", "tag": ["Medioevo"] }));
    let there = moved(&moved(&l));
    same(&l, &there, &[format!("/api/books/{a}"), format!("/api/books/{a}/history"), "/api/overview".into(), "/api/stats/collection".into(), "/api/authors".into(), "/api/publishers".into(), "/api/tags".into()]);
}

#[test]
fn a_restore_takes_the_place_of_what_was_there() {
    let l = lib();
    rose(&l);
    let there = lib();
    for t in ["Vecchio", "Altro"] { there.book(json!({ "titolo": t })); }
    assert_eq!(there.send("/api/restore", &l.file("/api/backup")).0, 200);
    assert_eq!(there.titles("/api/books"), ["Il nome della rosa"]);
    // what was there was copied first, and can be taken back
    let c = there.get("/api/copies")["items"].as_array().unwrap().clone();
    assert!(!c.is_empty(), "a copy is made before");
    there.post("/api/copies/restore", json!({ "nome": c[0]["nome"] }));
    let mut back: Vec<String> = there.titles("/api/books").iter().map(|t| t.to_string()).collect();
    back.sort();
    assert_eq!(back, ["Altro", "Vecchio"]);
}
