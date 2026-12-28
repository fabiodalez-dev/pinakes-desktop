//! The functions of the program meeting one another: what one of them does to an item, as the others tell it.
mod common;
use common::*;
use serde_json::{json, Value};

fn now() -> String { pinakes_core::catalog::today() }
fn n(l: &Lib, p: &str) -> i64 { let v = l.get(p); v["total"].as_i64().or_else(|| v["items"].as_array().map(|a| a.len() as i64)).unwrap() }
/// The row with this name in a list, and what it counts.
fn counted(l: &Lib, list: &str, name: &str) -> Option<i64> { l.get(list)["items"].as_array().unwrap().iter().find(|x| x["nome"] == name).map(|x| x["in_casa"].as_i64().or_else(|| x["libri"].as_i64()).unwrap()) }
fn sell(l: &Lib, id: i64) -> Value { l.post(&format!("/api/books/{id}/leave"), json!({ "motivo": "venduto", "prezzo": 5 })) }
fn returns(l: &Lib, id: i64) { l.del(&format!("/api/books/{id}/leave")); }
fn bin(l: &Lib, id: i64) { l.del(&format!("/api/books/{id}")); }
fn unbin(l: &Lib, id: i64) { l.post(&format!("/api/books/{id}/restore"), Value::Null); }

/// Two items that have everything in common, on a shelf, in a collection made by hand and in one that fills itself.
struct House { l: Lib, a: i64, b: i64, shelf: i64, hand: i64, own: i64 }
fn house() -> House {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "nome": "Studio", "tipo": "stanza" }))["id"].as_i64().unwrap();
    let genre = l.post("/api/genres", json!({ "nome": "Gialli" }))["id"].clone();
    let [a, b] = ["Il nome della rosa", "Il pendolo di Foucault"].map(|t| l.book(json!({ "titolo": t, "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "genere_id": genre, "collana": "Tascabili",
        "tag": ["Medioevo"], "posizione_id": shelf, "prezzo": 10, "data_acquisizione": now(), "numero_pagine": 300, "lingua": "Italiano" })));
    let hand = l.post("/api/collections", json!({ "nome": "Miei" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/collections/{hand}/books"), json!({ "ids": [a, b] }));
    let own = l.post("/api/collections", json!({ "nome": "Bompiani in casa", "regole": "q=il" }))["id"].as_i64().unwrap();
    House { l, a, b, shelf, hand, own }
}
/// Everything that counts items says `many`, and what it opens lists as many.
fn everywhere(h: &House, many: i64) {
    let l = &h.l;
    for (list, name) in [("/api/authors", "Umberto Eco"), ("/api/publishers", "Bompiani"), ("/api/genres", "Gialli"), ("/api/tags", "Medioevo"), ("/api/shelves", "Studio"), ("/api/series/tree", "Tascabili"), ("/api/collections", "Miei"), ("/api/collections", "Bompiani in casa")] {
        assert_eq!(counted(l, list, name), Some(many), "{list} {name}");
    }
    for q in [format!("posto={}", h.shelf), format!("raccolta={}", h.hand), format!("raccolta={}", h.own), "lingua=Italiano".into(), "q=eco".into()] { assert_eq!(n(l, &format!("/api/books?{q}")), many, "{q}"); }
    assert_eq!(l.get("/api/overview")["totali"]["libri"], many);
    assert_eq!(l.get("/api/stats/collection")["totali"]["titoli"], many);
}

#[test]
fn what_left_is_counted_nowhere_and_what_came_back_everywhere() {
    let h = house();
    everywhere(&h, 2);
    sell(&h.l, h.a);
    everywhere(&h, 1);
    returns(&h.l, h.a);
    everywhere(&h, 2);
}

#[test]
fn what_is_in_the_bin_is_counted_nowhere_and_comes_back_everywhere() {
    let h = house();
    bin(&h.l, h.b);
    everywhere(&h, 1);
    unbin(&h.l, h.b);
    everywhere(&h, 2);
}

#[test]
fn an_item_that_came_back_is_on_its_shelf_in_its_collection_and_in_its_order() {
    let h = house();
    let before = h.l.get(&format!("/api/books/{}", h.a));
    sell(&h.l, h.a);
    returns(&h.l, h.a);
    let after = h.l.get(&format!("/api/books/{}", h.a));
    for k in ["posizione_id", "posizione_progressiva", "collana", "tag", "genere_id", "autori", "editori", "prezzo", "data_acquisizione"] { assert_eq!(before[k], after[k], "{k}"); }
    assert_eq!(h.l.titles(&format!("/api/books?raccolta={}&sort=raccolta", h.hand)).len(), 2);
}

#[test]
fn a_sold_item_gives_its_centimetres_back_to_the_shelf() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "nome": "Mensola", "tipo": "mensola", "larghezza_cm": 40 }))["id"].as_i64().unwrap();
    let [a, _] = ["Uno", "Due"].map(|t| l.book(json!({ "titolo": t, "posizione_id": s, "numero_pagine": 300 })));
    let room = |l: &Lib| l.get(&format!("/api/shelves/{s}/room"));
    let full = room(&l);
    sell(&l, a);
    let half = room(&l);
    assert!(full["copie"] == 2 && half["copie"] == 1 && half["occupati_cm"].as_f64() < full["occupati_cm"].as_f64() && half["liberi_cm"].as_f64() > full["liberi_cm"].as_f64(), "{full} {half}");
    returns(&l, a);
    assert_eq!(room(&l), full);
}

#[test]
fn a_box_counts_what_is_in_it_also_after_something_was_sold_or_thrown_away() {
    let h = house();
    let t = h.l.post("/api/moving", json!({ "nome": "Casa nuova" }))["id"].clone();
    let x = h.l.post(&format!("/api/moving/{t}/boxes"), json!({}));
    let (x, place) = (x["id"].clone(), x["posizione_id"].clone());
    for i in [h.a, h.b] { h.l.post(&format!("/api/moving/boxes/{x}/pack"), json!({ "codice": format!("LIB-{i:06}") })); }
    let inside = |l: &Lib| { let b = l.get(&format!("/api/moving/boxes/{x}")); (b["dentro"].as_i64().unwrap(), b["voci"].as_array().unwrap().len() as i64, n(l, &format!("/api/books?posizione={place}"))) };
    assert_eq!(inside(&h.l), (2, 2, 2));
    sell(&h.l, h.a);
    assert_eq!(inside(&h.l), (1, 1, 1));
    bin(&h.l, h.b);
    assert_eq!(inside(&h.l), (0, 0, 0));
    returns(&h.l, h.a);
    unbin(&h.l, h.b);
    assert_eq!(inside(&h.l), (2, 2, 2));
}

#[test]
fn an_order_thrown_away_is_no_longer_on_its_way() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1, "prezzo": 20 }));
    l.put(&format!("/api/books/{w}/order"), json!({ "acquisto": "ordinato" }));
    let on_its_way = |l: &Lib| { let o = l.get("/api/orders"); (o["n"].as_i64().unwrap(), o["impegnato"].as_f64().unwrap(), o["items"].as_array().unwrap().len()) };
    assert_eq!(on_its_way(&l), (1, 20.0, 1));
    bin(&l, w);
    assert_eq!(on_its_way(&l), (0, 0.0, 0));
    unbin(&l, w);
    assert_eq!(on_its_way(&l), (1, 20.0, 1));
}

#[test]
fn money_counts_when_the_wish_arrives_and_not_before() {
    let l = lib();
    let month = |l: &Lib| l.get("/api/stats/budget")["mese"]["speso"].as_f64().unwrap();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1, "prezzo": 20 }));
    l.put(&format!("/api/books/{w}/order"), json!({ "acquisto": "in_arrivo" }));
    assert_eq!(month(&l), 0.0);
    l.put(&format!("/api/books/{w}"), json!({ "is_desiderata": 0, "data_acquisizione": now() }));
    assert_eq!((month(&l), l.get("/api/orders")["n"].clone()), (20.0, json!(0)));
}

#[test]
fn money_spent_on_something_sold_was_spent_all_the_same() {
    let h = house();
    let year = |l: &Lib| { let v = l.get("/api/stats/budget"); (v["totali"]["speso"].as_f64().unwrap(), v["totali"]["n"].as_i64().unwrap(), v["ricavato"]["ricavato"].as_f64().unwrap()) };
    assert_eq!(year(&h.l), (20.0, 2, 0.0));
    sell(&h.l, h.a);
    assert_eq!(year(&h.l), (20.0, 1, 5.0), "the amount stays, the items one can open are those still here");
    bin(&h.l, h.b);
    assert_eq!(year(&h.l).0, 10.0, "what is in the bin was a mistake");
}

#[test]
fn the_history_of_an_item_survives_its_leaving() {
    let h = house();
    h.l.put(&format!("/api/books/{}", h.a), json!({ "edizione": "Terza" }));
    let before = h.l.get(&format!("/api/books/{}/history", h.a))["total"].clone();
    sell(&h.l, h.a);
    returns(&h.l, h.a);
    assert_eq!(h.l.get(&format!("/api/books/{}/history", h.a))["total"], before);
}

#[test]
fn a_change_cannot_be_put_back_on_something_that_is_not_here() {
    let h = house();
    let g = h.l.put(&format!("/api/books/{}", h.a), json!({ "edizione": "Terza" }))["gruppo"].clone();
    bin(&h.l, h.a);
    assert_eq!(h.l.no("POST", &format!("/api/books/{}/history/group/{g}/restore", h.a), Value::Null).0, 404);
    unbin(&h.l, h.a);
    h.l.post(&format!("/api/books/{}/history/group/{g}/restore", h.a), Value::Null);
    assert!(h.l.get(&format!("/api/books/{}", h.a))["edizione"].is_null());
}

#[test]
fn an_edition_in_the_bin_is_no_other_edition() {
    let l = lib();
    let [a, b] = [1980, 2010].map(|y| l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }], "anno_pubblicazione": y })));
    let others = |l: &Lib| l.get(&format!("/api/books/{a}/editions"))["items"].as_array().unwrap().len();
    assert_eq!(others(&l), 1);
    bin(&l, b);
    assert_eq!(others(&l), 0);
    unbin(&l, b);
    assert_eq!(others(&l), 1);
    // what left was read and owned: it is still told, and said to have left
    sell(&l, b);
    assert_eq!(l.get(&format!("/api/books/{a}/editions"))["items"][0]["stato"], "uscito");
}

#[test]
fn a_collection_that_fills_itself_follows_the_shelf_it_asks_for() {
    let l = lib();
    let [a, b] = ["Alta", "Bassa"].map(|t| l.post("/api/shelves", json!({ "nome": t, "tipo": "stanza" }))["id"].as_i64().unwrap());
    let i = l.book(json!({ "titolo": "Uno", "posizione_id": a }));
    let r = l.post("/api/collections", json!({ "nome": "In alto", "regole": format!("posizione={a}") }))["id"].as_i64().unwrap();
    assert_eq!(n(&l, &format!("/api/books?raccolta={r}")), 1);
    l.put(&format!("/api/books/{i}"), json!({ "posizione_id": b }));
    assert_eq!((n(&l, &format!("/api/books?raccolta={r}")), counted(&l, "/api/collections", "In alto")), (0, Some(0)));
}

#[test]
fn a_collection_that_fills_itself_takes_nothing_by_hand() {
    let h = house();
    assert!(h.l.no("POST", &format!("/api/collections/{}/books", h.own), json!({ "ids": [h.a] })).0 >= 400);
    assert_eq!(counted(&h.l, "/api/collections", "Bompiani in casa"), Some(2));
}

#[test]
fn something_on_loan_does_not_go_in_the_bin() {
    let h = house();
    let loan = h.l.post("/api/loans", json!({ "libro_id": h.a, "persona": "Marta" }))["id"].clone();
    assert_eq!(h.l.no("DELETE", &format!("/api/books/{}", h.a), Value::Null).0, 409);
    everywhere(&h, 2);
    h.l.post(&format!("/api/loans/{loan}/return"), json!({}));
    bin(&h.l, h.a);
    everywhere(&h, 1);
}

#[test]
fn a_loan_given_back_is_available_again_and_its_notice_is_gone() {
    let h = house();
    let loan = h.l.post("/api/loans", json!({ "libro_id": h.a, "persona": "Marta", "data_prestito": "2025-01-01", "data_scadenza": "2025-02-01" }))["id"].clone();
    let late = |l: &Lib| l.get("/api/notices")["items"].as_array().unwrap().iter().filter(|x| x["tipo"] == "scaduto").count();
    assert_eq!((late(&h.l), n(&h.l, "/api/loans?stato=scaduti"), n(&h.l, "/api/books?disponibili=1")), (1, 1, 1));
    h.l.post(&format!("/api/loans/{loan}/return"), json!({}));
    assert_eq!((late(&h.l), n(&h.l, "/api/loans?stato=scaduti"), n(&h.l, "/api/books?disponibili=1")), (0, 0, 2));
}

#[test]
fn authors_made_one_carry_their_works_and_their_followers() {
    let l = lib();
    for (t, a) in [("Uno", "Stephen King"), ("Due", "King Stephen E.")] { l.book(json!({ "titolo": t, "autori": [{ "nome": a }] })); }
    let id = |l: &Lib, name: &str| l.get("/api/authors")["items"].as_array().unwrap().iter().find(|x| x["nome"] == name).map(|x| x["id"].as_i64().unwrap());
    let (keep, gone) = (id(&l, "Stephen King").unwrap(), id(&l, "King Stephen E.").unwrap());
    l.post("/api/releases/follow", json!({ "autore_id": gone }));
    l.post("/api/authors/merge", json!({ "tieni": keep, "altri": [gone] }));
    assert_eq!((counted(&l, "/api/authors", "Stephen King"), id(&l, "King Stephen E.")), (Some(2), None));
    let followed = l.get("/api/releases")["seguiti"].as_array().unwrap().clone();
    assert!(followed.len() == 1 && followed[0]["autore_id"] == keep, "{followed:?}");
}

#[test]
fn the_same_author_is_followed_once() {
    let l = lib();
    l.book(json!({ "titolo": "It", "autori": [{ "nome": "Stephen King" }] }));
    for _ in 0..2 { l.call("POST", "/api/releases/follow", json!({ "autore_id": 1 })); }
    assert_eq!(l.get("/api/releases")["seguiti"].as_array().unwrap().len(), 1);
}

#[test]
fn two_records_made_one_keep_loans_quotations_and_collections() {
    let l = lib();
    let [a, b] = ["Il nome della rosa", "Nome della rosa"].map(|t| l.book(json!({ "titolo": t, "autori": [{ "nome": "Umberto Eco" }] })));
    let hand = l.post("/api/collections", json!({ "nome": "Miei" }))["id"].clone();
    l.post(&format!("/api/collections/{hand}/books"), json!({ "ids": [b] }));
    l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "Stat rosa pristina nomine", "citazione": 1 }));
    let loan = l.post("/api/loans", json!({ "libro_id": b, "persona": "Marta", "data_prestito": "2024-01-01" }))["id"].clone();
    l.post(&format!("/api/loans/{loan}/return"), json!({ "data": "2024-02-01" }));
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!(n(&l, "/api/books"), 1);
    assert_eq!(l.get(&format!("/api/books/{a}/diary"))["appunti"][0]["testo"], "Stat rosa pristina nomine");
    assert_eq!((n(&l, &format!("/api/loans?libro={a}&stato=tutti")), n(&l, &format!("/api/books?raccolta={hand}"))), (1, 1));
}

#[test]
fn a_shelf_taken_away_leaves_its_items_without_a_place() {
    let h = house();
    h.l.del(&format!("/api/shelves/{}", h.shelf));
    assert_eq!((n(&h.l, "/api/books"), n(&h.l, "/api/books?senza_posizione=1")), (2, 2));
    assert!(h.l.get(&format!("/api/books/{}", h.a))["posizione"].as_str().unwrap_or("").is_empty());
}

#[test]
fn a_tag_with_another_name_is_the_same_tag() {
    let h = house();
    let t = h.l.get("/api/tags")["items"][0]["id"].clone();
    let q = format!("/api/books?tag={t}");
    assert_eq!(n(&h.l, &q), 2);
    h.l.put(&format!("/api/tags/{t}"), json!({ "nome": "Età di mezzo" }));
    assert_eq!((n(&h.l, &q), counted(&h.l, "/api/tags", "Età di mezzo"), counted(&h.l, "/api/tags", "Medioevo")), (2, Some(2), None));
}

#[test]
fn pages_read_today_are_the_same_wherever_they_are_told() {
    let h = house();
    for (id, p, m) in [(h.a, 12, 20), (h.b, 30, 40)] { h.l.post(&format!("/api/books/{id}/sessions"), json!({ "pagine": p, "minuti": m })); }
    let (habit, list) = (h.l.get("/api/reading/habit"), h.l.get(&format!("/api/sessions?giorno={}", now())));
    assert_eq!((&habit["oggi"]["pagine"], &habit["oggi"]["minuti"]), (&json!(42), &json!(60)));
    assert_eq!((&list["pagine"], &list["minuti"], &list["total"]), (&json!(42), &json!(60), &json!(2)));
}

#[test]
fn a_reader_of_the_house_has_a_reading_of_their_own() {
    let h = house();
    h.l.put(&format!("/api/books/{}", h.a), json!({ "stato_lettura": "letto", "rating": 5 }));
    let anna = h.l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    h.l.put("/api/readers/now", json!({ "id": anna }));
    let b = h.l.get(&format!("/api/books/{}", h.a));
    assert!(b["stato_lettura"] == "da_leggere" && b["rating"].is_null(), "{b}");
    assert_eq!(n(&h.l, "/api/books?stato=letto"), 0);
    h.l.put("/api/readers/now", json!({ "id": null }));
    assert_eq!(n(&h.l, "/api/books?stato=letto"), 1);
}

#[test]
fn what_is_kept_from_somebody_is_kept_from_their_phone_and_not_from_the_computer() {
    let h = house();
    let anna = h.l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    h.l.put(&format!("/api/books/{}/hidden", h.a), json!({ "lettori": [anna] }));
    everywhere(&h, 2);
    // whoever sits at the computer can do everything there: a count that hid something would only be wrong
    h.l.put("/api/readers/now", json!({ "id": anna }));
    everywhere(&h, 2);
    let who = h.l.get("/api/readers")["items"].as_array().unwrap().iter().find(|r| r["id"] == anna).unwrap().clone();
    assert_eq!(who["nascosti"], 1, "{who}");
}

#[test]
fn one_copy_sold_leaves_the_other_and_the_item_where_it_was() {
    let h = house();
    h.l.put(&format!("/api/books/{}", h.a), json!({ "copie_totali": 2 }));
    sell(&h.l, h.a);
    everywhere(&h, 2);
    assert_eq!((h.l.get(&format!("/api/books/{}", h.a))["copie_totali"].clone(), h.l.get("/api/left")["total"].clone()), (json!(1), json!(1)));
}

#[test]
fn a_wish_is_in_no_count_of_what_is_owned() {
    let h = house();
    h.l.book(json!({ "titolo": "Il cimitero di Praga", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "is_desiderata": 1, "lingua": "Italiano" }));
    assert_eq!((counted(&h.l, "/api/authors", "Umberto Eco"), counted(&h.l, "/api/publishers", "Bompiani")), (Some(2), Some(2)));
    assert_eq!((h.l.get("/api/overview")["totali"]["libri"].clone(), h.l.get("/api/overview")["totali"]["desiderata"].clone()), (json!(2), json!(1)));
}
