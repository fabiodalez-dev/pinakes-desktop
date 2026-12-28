//! In questo giorno: a quotation of the diary for the day, and what happened on this day in other years.
//! The day is given, so that a test can live through a month in a moment.
mod common;
use chrono::NaiveDate;
use common::*;
use pinakes_core::{readers, today};
use serde_json::{json, Value};
use std::{collections::BTreeSet, time::Instant};

fn d(s: &str) -> NaiveDate { s.parse().unwrap() }
fn on(l: &Lib, day: &str) -> Value { today::show(&l.0.db(), d(day)).unwrap() }
fn quote(l: &Lib, book: i64, words: &str) -> i64 { l.post(&format!("/api/books/{book}/notes"), json!({ "testo": words, "citazione": 1, "pagina": "12" }))["id"].as_i64().unwrap() }
fn said(l: &Lib, day: &str) -> i64 { on(l, day)["citazione"]["id"].as_i64().unwrap() }
fn days(l: &Lib, days: &[&str]) -> Vec<i64> { days.iter().map(|day| said(l, day)).collect() }
fn set(v: &[i64]) -> BTreeSet<i64> { v.iter().copied().collect() }
fn came(l: &Lib, title: &str, day: &str) -> i64 { l.book(json!({ "titolo": title, "data_acquisizione": day })) }
fn read(l: &Lib, book: i64, b: Value) { l.post(&format!("/api/books/{book}/readings"), b); }
fn lend(l: &Lib, book: i64, who: &str, day: &str) -> i64 { l.post("/api/loans", json!({ "libro_id": book, "persona": who, "data_prestito": day, "data_scadenza": "" }))["id"].as_i64().unwrap() }
/// What a card remembers: the kind, the years gone by, the title.
fn memories(h: &Value) -> Vec<(String, i64, String)> { h["ricordi"].as_array().unwrap().iter().map(|x| (x["tipo"].as_str().unwrap().into(), x["anni"].as_i64().unwrap(), x["titolo"].as_str().unwrap_or("").into())).collect() }
fn m(kind: &str, years: i64, title: &str) -> (String, i64, String) { (kind.into(), years, title.into()) }
fn person(l: &Lib, name: &str) -> i64 { l.post("/api/readers", json!({ "nome": name }))["id"].as_i64().unwrap() }
fn sits(l: &Lib, who: Option<i64>) { l.put("/api/readers/now", json!({ "id": who })); }

#[test]
fn a_quotation_a_day_the_same_all_day_and_every_one_before_any_comes_again() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }] })), l.book(json!({ "titolo": "Dune" })));
    let h = on(&l, "2026-03-01");
    assert!(h["mostra"] == true && h["giorno"] == "2026-03-01" && h["citazione"].is_null() && h["ricordi"] == json!([]), "{h}");
    // a note is not a quotation
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Una nota qualsiasi" }));
    assert!(on(&l, "2026-03-01")["citazione"].is_null());
    let one = quote(&l, a, "Stat rosa pristina nomine");
    let q = on(&l, "2026-03-01")["citazione"].clone();
    assert_eq!(q, json!({ "id": one, "testo": "Stat rosa pristina nomine", "pagina": "12", "libro_id": a, "titolo": "Il nome della rosa", "autore": "Umberto Eco", "tipo_media": "libro", "altre": 0 }));
    // with one alone there is no other to ask for
    assert_eq!(today::another(&l.0.db(), d("2026-03-01")).unwrap()["citazione"]["id"], one);
    let all = set(&[one, quote(&l, a, "Nomina nuda tenemus"), quote(&l, b, "La paura uccide la mente"), quote(&l, b, "Il dormiente deve svegliarsi")]);
    // the same for the whole day, whatever is written meanwhile
    for _ in 0..3 { assert_eq!(on(&l, "2026-03-01")["citazione"]["id"], one); }
    assert_eq!(on(&l, "2026-03-01")["citazione"]["altre"], 3);
    // four days, four quotations; then they begin again, and not from the one of the day before
    let first = days(&l, &["2026-03-01", "2026-03-02", "2026-03-03", "2026-03-04"]);
    assert_eq!(set(&first), all, "{first:?}");
    let second = days(&l, &["2026-03-05", "2026-03-06", "2026-03-07", "2026-03-08"]);
    assert!(set(&second) == all && second[0] != first[3], "{first:?} {second:?}");
    // «un'altra»: one not yet seen, which then stays for the day
    let was = said(&l, "2026-03-09");
    let other = today::another(&l.0.db(), d("2026-03-09")).unwrap()["citazione"]["id"].as_i64().unwrap();
    assert!(other != was && all.contains(&other) && said(&l, "2026-03-09") == other, "{was} {other}");
    // one written half-way has its day before the others come back; the days the program stays closed are not counted
    let new = quote(&l, b, "Il mistero della vita non è un problema da risolvere");
    let rest = days(&l, &["2026-03-10", "2026-03-15", "2026-03-16"]);
    assert!(set(&rest).len() == 3 && rest.contains(&new) && !rest.contains(&was) && !rest.contains(&other), "{rest:?}");
    // asked again and again, another goes through all of them
    let mut seen = vec![said(&l, "2026-03-17")];
    for _ in 0..4 { seen.push(today::another(&l.0.db(), d("2026-03-17")).unwrap()["citazione"]["id"].as_i64().unwrap()); }
    assert_eq!(set(&seen).len(), 5, "{seen:?}");
    // the one of today taken away: another has the day
    let gone = said(&l, "2026-03-18");
    l.del(&format!("/api/notes/{gone}"));
    let now = said(&l, "2026-03-18");
    assert!(now != gone && said(&l, "2026-03-18") == now);
    // an item in the bin takes its quotations with it
    l.del(&format!("/api/books/{b}"));
    let left = days(&l, &["2026-03-19", "2026-03-20", "2026-03-21", "2026-03-22", "2026-03-23"]);
    let of_a: BTreeSet<i64> = l.get(&format!("/api/books/{a}/diary"))["appunti"].as_array().unwrap().iter().filter(|x| x["citazione"] == 1).map(|x| x["id"].as_i64().unwrap()).collect();
    assert!(!of_a.is_empty() && set(&left).is_subset(&of_a), "{left:?} {of_a:?}");
}

#[test]
fn what_happened_on_this_day_in_other_years() {
    let l = lib();
    let (dune, emma, ulisse) = (came(&l, "Dune", "2020-03-10"), came(&l, "Emma", "2019-05-05"), came(&l, "Ulisse", "2024-03-10"));
    read(&l, emma, json!({ "inizio": "2021-03-10", "fine": "2021-04-02" }));
    read(&l, dune, json!({ "inizio": "2023-02-01", "fine": "2023-03-10", "voto": 5 }));
    read(&l, ulisse, json!({ "inizio": "2018-01-01", "fine": "2018-03-10" }));
    let loan = lend(&l, ulisse, "Marta", "2025-03-10");
    // one of each kind before a second of any, and of each kind the oldest: what was finished, begun, lent, and what came
    let h = on(&l, "2026-03-10");
    assert_eq!(memories(&h), [m("finito", 8, "Ulisse"), m("iniziato", 5, "Emma"), m("prestato", 1, "Ulisse")], "{h}");
    assert_eq!(h["ricordi"][0], json!({ "tipo": "finito", "anni": 8, "giorno": "2018-03-10", "libro_id": ulisse, "titolo": "Ulisse", "tipo_media": "libro" }));
    assert_eq!(h["ricordi"][2], json!({ "tipo": "prestato", "anni": 1, "giorno": "2025-03-10", "libro_id": ulisse, "titolo": "Ulisse", "tipo_media": "libro", "persona": "Marta", "prestito_id": loan }));
    // what is of this year is no memory yet, and neither is the day beside
    read(&l, emma, json!({ "inizio": "2026-03-10" }));
    assert_eq!(memories(&on(&l, "2026-03-10")).len(), 3);
    assert_eq!(memories(&on(&l, "2026-03-11")), []);
    // a reading given up was begun, not finished
    read(&l, dune, json!({ "inizio": "2017-04-02", "fine": "2017-04-02", "abbandonata": 1 }));
    assert_eq!(memories(&on(&l, "2026-04-02")), [m("finito", 5, "Emma"), m("iniziato", 9, "Dune")]);
    // with fewer kinds the second ones follow
    l.del(&format!("/api/loans/{loan}"));
    for x in l.get(&format!("/api/books/{emma}/diary"))["letture"].as_array().unwrap().clone() { l.del(&format!("/api/readings/{}", x["id"])); }
    assert_eq!(memories(&on(&l, "2026-03-10")), [m("finito", 8, "Ulisse"), m("arrivato", 6, "Dune"), m("finito", 3, "Dune")]);
    // what came in: one title by its name, many of a day by their number, which is the one the catalogue lists
    let h = on(&l, "2026-05-05");
    assert_eq!(h["ricordi"], json!([{ "tipo": "arrivato", "anni": 7, "giorno": "2019-05-05", "n": 1, "libro_id": emma, "titolo": "Emma", "tipo_media": "libro" }]));
    came(&l, "Persuasione", "2019-05-05"); came(&l, "Mansfield Park", "2019-05-05");
    l.book(json!({ "titolo": "Un desiderio", "is_desiderata": 1, "data_acquisizione": "2019-05-05" }));
    let bin = came(&l, "Buttato", "2019-05-05");
    l.del(&format!("/api/books/{bin}"));
    let h = on(&l, "2026-05-05");
    assert_eq!(h["ricordi"], json!([{ "tipo": "arrivato", "anni": 7, "giorno": "2019-05-05", "n": 3, "libro_id": emma, "titolo": "Emma", "tipo_media": "libro" }]));
    // as the page of the collection asks for them
    assert_eq!(l.get("/api/books?entrati_da=2019-05-05&entrati_a=2019-05-05&desiderata=0")["total"], 3);
}

#[test]
fn the_twenty_ninth_of_february_is_remembered_on_the_twenty_eighth_when_the_year_has_none() {
    let l = lib();
    let (a, b) = (came(&l, "Bisestile", "2024-02-29"), came(&l, "Del giorno prima", "2023-02-28"));
    read(&l, a, json!({ "inizio": "2020-02-01", "fine": "2020-02-29" }));
    assert_eq!(memories(&on(&l, "2026-02-28")), [m("finito", 6, "Bisestile"), m("arrivato", 3, "Del giorno prima"), m("arrivato", 2, "Bisestile")]);
    assert_eq!(memories(&on(&l, "2026-03-01")), []);
    // in a year that has the day, each has its own
    assert_eq!(memories(&on(&l, "2028-02-28")), [m("arrivato", 5, "Del giorno prima")]);
    assert_eq!(memories(&on(&l, "2028-02-29")), [m("finito", 8, "Bisestile"), m("arrivato", 4, "Bisestile")]);
    let _ = b;
}

#[test]
fn nothing_of_somebody_else_and_nothing_of_what_is_kept_from_one() {
    let l = lib();
    let (dune, secret) = (came(&l, "Dune", "2020-03-10"), came(&l, "Segreto", "2021-03-10"));
    let mine = quote(&l, dune, "La paura uccide la mente");
    read(&l, dune, json!({ "inizio": "2023-02-01", "fine": "2023-03-10" }));
    lend(&l, secret, "Marta", "2022-03-10");
    let anna = person(&l, "Anna");
    assert_eq!(memories(&on(&l, "2026-03-10")), [m("finito", 3, "Dune"), m("prestato", 4, "Segreto"), m("arrivato", 6, "Dune")]);
    // Anna, at the computer: the library is of the house, the diary is not
    sits(&l, Some(anna));
    let hers = quote(&l, dune, "Il dormiente deve svegliarsi");
    read(&l, secret, json!({ "inizio": "2019-03-10" }));
    {
        let _anna = readers::As::new(readers::Who { id: anna, limited: false, away: false });
        let h = on(&l, "2026-03-10");
        assert!(h["citazione"]["id"] == hers && h["citazione"]["altre"] == 0, "{h}");
        assert_eq!(memories(&h), [m("iniziato", 7, "Segreto"), m("prestato", 4, "Segreto"), m("arrivato", 6, "Dune")]);
        // each has their own turn of quotations, and their own way of having the card
        today::keep(&l.0.db(), false).unwrap();
        assert_eq!(on(&l, "2026-03-10"), json!({ "mostra": false, "giorno": "2026-03-10", "citazione": null, "ricordi": [] }));
    }
    sits(&l, None);
    let h = on(&l, "2026-03-10");
    assert!(h["mostra"] == true && h["citazione"]["id"] == mine && h["citazione"]["altre"] == 0, "{h}");
    assert_eq!(memories(&h), [m("finito", 3, "Dune"), m("prestato", 4, "Segreto"), m("arrivato", 6, "Dune")]);
    // an item kept from her, when she comes in from another room: neither its arrival, nor its loan, nor what she wrote of it
    l.put(&format!("/api/books/{secret}/hidden"), json!({ "lettori": [anna] }));
    let _anna = readers::As::new(readers::Who { id: anna, limited: true, away: true });
    today::keep(&l.0.db(), true).unwrap();
    assert_eq!(memories(&on(&l, "2026-03-10")), [m("arrivato", 6, "Dune")]);
}

#[test]
fn the_card_is_asked_for_changed_and_put_away_through_the_door() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Dune" }));
    let (one, two) = (quote(&l, a, "La paura uccide la mente"), quote(&l, a, "Il dormiente deve svegliarsi"));
    let h = l.get("/api/overview/today");
    let first = h["citazione"]["id"].as_i64().unwrap();
    assert!(h["mostra"] == true && [one, two].contains(&first) && h["giorno"].as_str().unwrap().len() == 10 && h["ricordi"] == json!([]), "{h}");
    assert_eq!(l.get("/api/overview/today")["citazione"]["id"], first);
    let other = l.post("/api/overview/today", json!({}))["citazione"]["id"].as_i64().unwrap();
    assert!(other != first && l.get("/api/overview/today")["citazione"]["id"] == other);
    // the old address of the facets is still where it was
    l.get("/api/overview/genere");
    l.put("/api/overview/today", json!({ "mostra": 0 }));
    let h = l.get("/api/overview/today");
    assert!(h["mostra"] == false && h["citazione"].is_null() && h["ricordi"] == json!([]), "{h}");
    // put away, it does not use up the quotations
    assert_eq!(l.post("/api/overview/today", json!({}))["mostra"], false);
    l.put("/api/overview/today", json!({ "mostra": 1 }));
    assert_eq!(l.get("/api/overview/today")["citazione"]["id"], other);
    assert_eq!(l.no("PUT", "/api/overview/today", json!({ "mostra": "forse" })).0, 422);
}

#[test]
fn a_large_library_remembers_at_once() {
    let l = lib();
    let mut csv = String::from("titolo;autori\n");
    for i in 0..3000 { csv += &format!("Titolo {i};Nome{} Cognome{}\n", i % 900, i % 900); }
    assert_eq!(l.send("/api/import?esegui=1", csv.as_bytes()).1["nuovi"], 3000);
    {
        let c = l.0.db();
        c.execute_batch("UPDATE main.libri SET data_acquisizione = date('2015-01-01', '+' || (id % 4000) || ' days');
            INSERT INTO main.appunti (libro_id, testo, citazione, quando) SELECT id, 'Frase ' || id, 1, '2020-01-01' FROM main.libri;
            INSERT INTO main.letture (libro_id, inizio, fine, abbandonata) SELECT id, date('2015-01-01', '+' || (id % 3000) || ' days'), date('2015-02-01', '+' || (id % 3000) || ' days'), 0 FROM main.libri;").unwrap();
    }
    let t = Instant::now();
    for day in ["2026-03-10", "2026-03-11", "2026-03-12"] { let h = on(&l, day); assert!(h["citazione"]["altre"] == 2999 && h["ricordi"].as_array().unwrap().len() == 3, "{h}"); }
    let ms = t.elapsed().as_millis();
    println!("three days of memories {ms} ms");
    assert!(ms < 3_000, "{ms} ms");
}
