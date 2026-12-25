//! The photograph of a shelf: what is read on the spines, and which books they are.
mod common;
use common::*;
use pinakes_core::spines::sure;
use serde_json::json;

#[test]
fn how_certain_a_match_is_comes_from_title_and_author() {
    assert_eq!(sure("UMBERTO ECO Il nome della rosa Bompiani", "Il nome della rosa", "Umberto Eco"), "sicuro");
    assert_eq!(sure("ECO IL NOME DELLA R0SA", "Il nome della rosa", "Umberto Eco"), "probabile", "a letter read wrong in a short word");
    assert_eq!(sure("Il nome della rosa", "Il nome della rosa", "Umberto Eco"), "probabile", "without who wrote it");
    assert_eq!(sure("Calvlno Le città invisibilì", "Le città invisibili", "Italo Calvino"), "sicuro");
    assert_eq!(sure("Emma", "Emma", "Jane Austen"), "dubbio", "one word is in many titles");
    assert_eq!(sure("George Orwell 1984", "1984", "George Orwell"), "sicuro");
    assert_eq!(sure("Homo faber Frisch", "La peste", "Albert Camus"), "");
}

#[test]
fn a_line_finds_the_book_that_is_here_or_those_of_the_catalogues() {
    let l = lib();
    let id = l.book(json!({ "titolo": "La peste", "autori": [{ "nome": "Albert Camus" }] }));
    let r = l.get("/api/spines/match?q=ALBERT%20CAMUS%20La%20peste%20Gallimard");
    assert_eq!((&r["mio"]["id"], &r["mio"]["certezza"], r["items"].as_array().unwrap().len()), (&json!(id), &json!("sicuro"), 0), "the catalogues are not asked for what is here");
    let r = l.get("/api/spines/match?q=nome%20della%20rosa%20eco");
    let first = &r["items"][0];
    assert!(r["mio"].is_null() && first["certezza"] == "sicuro" && first["titolo"].as_str().unwrap().contains("nome della rosa"), "{r}");
    assert!(first["isbn"].is_string());
    let order: Vec<usize> = r["items"].as_array().unwrap().iter().map(|i| ["sicuro", "probabile", "dubbio"].iter().position(|x| i["certezza"] == *x).unwrap()).collect();
    assert!(order.is_sorted(), "the surest comes first: {order:?}");
    assert_eq!(l.get("/api/books")["total"], 1, "looking adds nothing");
    assert_eq!(l.no("GET", "/api/spines/match?q=..", json!(null)).0, 422);
}

#[test]
fn what_is_not_a_photograph_is_refused() {
    let l = lib();
    assert_eq!(l.send("/api/spines", b"%PDF-1.4").0, 422);
    assert_eq!(l.get("/api/spines")["legge"], cfg!(target_os = "macos"));
}

/// The shelf is drawn for this test: seven books standing, written upwards and downwards; two more on the shelf below, and two lying down.
#[cfg(target_os = "macos")]
#[test]
fn the_spines_are_read_one_line_a_book() {
    let l = lib();
    let (s, r) = l.send("/api/spines", &std::fs::read(fixtures().join("scaffale.jpg")).unwrap());
    // a machine without a screen may have no reader: here there is one
    if s == 500 && std::env::var_os("CI").is_some() { return; }
    assert_eq!(s, 200, "{r}");
    let lines: Vec<&str> = r["righe"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    let books = [("Il nome della rosa", "Umberto Eco"), ("Homo faber", "Max Frisch"), ("La peste", "Albert Camus"), ("La tregua", "Primo Levi"), ("La storia", "Elsa Morante"), ("Le città invisibili", "Italo Calvino"), ("Orlando", "Virginia Woolf"), ("Gente di Dublino", "James Joyce"), ("La luna e i falò", "Cesare Pavese"), ("Orgoglio e pregiudizio", "Jane Austen"), ("1984", "George Orwell")];
    assert_eq!(lines.len(), books.len(), "{lines:#?}");
    for (line, (t, a)) in lines.iter().zip(books) { assert_eq!(sure(line, t, a), "sicuro", "{line} / {t}: {lines:#?}"); }
}
