//! Series, loans and figures: what a person does with them, and that every number is what is found behind it.
mod common;
use common::*;
use pinakes_core::{Reply, Req};
use serde_json::{json, Value};

fn len(v: &Value) -> usize { v.as_array().unwrap().len() }
fn ids(v: &Value) -> Vec<i64> { v.as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect() }
fn day(n: i64) -> String { (chrono::Local::now().date_naive() + chrono::Duration::days(n)).format("%Y-%m-%d").to_string() }
fn volume(l: &Lib, series: &str, n: &str, more: Value) -> i64 {
    let mut b = json!({ "titolo": format!("Volume {n}"), "collana": series, "numero_serie": n, "autori": [{ "nome": "Ada Neri" }], "editori": [{ "nome": "Alfa" }], "lingua": "italiano", "tipo_media": "fumetto" });
    for (k, v) in more.as_object().into_iter().flatten() { b[k] = v.clone(); }
    l.book(b)
}
fn series(l: &Lib, name: &str) -> i64 { l.get("/api/series/tree?tutte=1")["items"].as_array().unwrap().iter().find(|x| x["nome"] == name).unwrap_or_else(|| panic!("{name}"))["id"].as_i64().unwrap() }

// ---- series ----------------------------------------------------------------------

#[test]
fn a_series_says_how_far_it_is_and_what_comes_next() {
    let l = lib();
    let a = volume(&l, "Saga", "1", json!({ "stato_lettura": "letto" }));
    let b = volume(&l, "Saga", "2", json!({}));
    volume(&l, "Saga", "2", json!({ "titolo": "Volume 2, ristampa" }));
    volume(&l, "Saga", "4-5", json!({}));
    let id = series(&l, "Saga");
    l.put(&format!("/api/series/{id}"), json!({ "volumi": 6, "gruppo": "Mondo", "ciclo": "Prima stagione", "ordine_ciclo": 1, "conclusa": 1 }));
    let s = l.get(&format!("/api/series/{id}/inside"));
    assert_eq!((&s["in_casa"], &s["finiti"], &s["presenti"], &s["numeri"]), (&json!(4), &json!(1), &json!(4), &json!(6)), "two copies of the second are one number, and 4-5 are two");
    assert_eq!((&s["mancano"], &s["doppi"], &s["prossimo"]), (&json!([3, 6]), &json!(["2"]), &json!(b)));
    assert_eq!((&s["gruppo"], &s["ciclo"], &s["ordine_ciclo"], &s["conclusa"]), (&json!("Mondo"), &json!("Prima stagione"), &json!(1), &json!(1)));
    // what is being read comes before what is only waiting; and nothing is next when all is read
    l.put(&format!("/api/books/{a}"), json!({ "stato_lettura": "in_lettura" }));
    assert_eq!(l.get(&format!("/api/series/{id}/inside"))["prossimo"], a);
    // the ones of the same group stand beside it, in the order of the cycles
    let two = l.post("/api/series", json!({ "nome": "Saga due", "gruppo": "mondo", "ciclo": "Seconda", "ordine_ciclo": 2 }))["id"].as_i64().unwrap();
    let zero = l.post("/api/series", json!({ "nome": "Antefatto", "gruppo": "Mondo", "ordine_ciclo": 0 }))["id"].as_i64().unwrap();
    l.post("/api/series", json!({ "nome": "Altro" }));
    assert_eq!(ids(&l.get(&format!("/api/series/{id}/inside"))["accanto"]), [zero, two]);
    assert_eq!(l.no("PUT", &format!("/api/series/{id}"), json!({ "ordine_ciclo": 70000 })).0, 422);
    // years are not numbers to count from one
    volume(&l, "Annate", "1999", json!({}));
    assert_eq!(l.get(&format!("/api/series/{}/inside", series(&l, "Annate")))["numeri"], Value::Null);
}

#[test]
fn volumes_are_numbered_and_added_in_one_go() {
    let l = lib();
    let (a, b, c) = (volume(&l, "Saga", "1", json!({})), volume(&l, "Saga", "2", json!({})), volume(&l, "Saga", "12 bis", json!({})));
    let (d, e) = (l.book(json!({ "titolo": "Fuori uno" })), l.book(json!({ "titolo": "Fuori due" })));
    let id = series(&l, "Saga");
    l.put(&format!("/api/series/{id}/numbers"), json!({ "numeri": [[b, "1"], [a, "2"], [c, ""]] }));
    let now = |l: &Lib| l.get(&format!("/api/series/{id}/inside"))["elementi"].as_array().unwrap().iter().map(|x| (x["id"].as_i64().unwrap(), x["numero_serie"].as_str().unwrap_or("").to_string())).collect::<Vec<_>>();
    assert!(now(&l).starts_with(&[(b, "1".into()), (a, "2".into())]) && now(&l)[2] == (c, "".into()), "{:?}", now(&l));
    // all or nothing: one that is not in it stops the others too
    assert_eq!(l.no("PUT", &format!("/api/series/{id}/numbers"), json!({ "numeri": [[a, "9"], [d, "3"]] })).0, 404);
    assert_eq!(now(&l)[1], (a, "2".into()));
    // added without a number, who was there keeps its own
    assert_eq!(l.post(&format!("/api/series/{id}/books"), json!({ "ids": [a, d] }))["aggiunti"], 1);
    assert!(now(&l).contains(&(a, "2".into())) && now(&l).contains(&(d, "".into())));
    assert_eq!(l.post(&format!("/api/series/{id}/books"), json!({ "ids": [d, e], "da": 3 }))["aggiunti"], 2);
    assert!(now(&l).contains(&(d, "3".into())) && now(&l).contains(&(e, "4".into())));
    // an item of another series keeps its first one, and has this too
    let x = volume(&l, "Prima", "7", json!({}));
    l.post(&format!("/api/series/{id}/books"), json!({ "ids": [x], "da": 9 }));
    assert!(now(&l).contains(&(x, "9".into())));
    assert_eq!(l.get(&format!("/api/books/{x}"))["numero_serie"], "7");
}

#[test]
fn a_missing_volume_becomes_a_wish() {
    let l = lib();
    volume(&l, "Saga", "1", json!({ "autori": [{ "nome": "Ada Neri" }, { "nome": "Solo Primo" }] }));
    volume(&l, "Saga", "4", json!({}));
    let id = series(&l, "Saga");
    let v = l.post(&format!("/api/series/{id}/wishes"), json!({ "numeri": [2, 3, 4, 99] }))["ids"].clone();
    assert_eq!(len(&v), 2, "the fourth is at home and there is no ninety-ninth");
    let w = l.get(&format!("/api/books/{}", v[0]));
    assert_eq!((&w["titolo"], &w["is_desiderata"], &w["collana"], &w["numero_serie"], &w["tipo_media"], &w["lingua"]), (&json!("Saga 2"), &json!(1), &json!("Saga"), &json!("2"), &json!("fumetto"), &json!("Italiano")));
    assert_eq!((len(&w["autori"]), &w["autori"][0]["nome"], &w["editori"][0]["nome"]), (1, &json!("Ada Neri"), &json!("Alfa")), "only who made all of them");
    let s = l.get(&format!("/api/series/{id}/inside"));
    assert_eq!((&s["mancano"], &s["desiderati"]), (&json!([2, 3]), &json!([2, 3])), "a wish does not fill the place");
    // asked twice it is wished once
    assert_eq!(len(&l.post(&format!("/api/series/{id}/wishes"), json!({ "numeri": [2, 3] }))["ids"]), 0);
    // bought, it fills it
    l.put(&format!("/api/books/{}", v[0]), json!({ "is_desiderata": 0 }));
    assert_eq!(l.get(&format!("/api/series/{id}/inside"))["mancano"], json!([3]));
}

#[test]
fn two_series_become_one_and_the_inner_ones_are_found_too() {
    let l = lib();
    volume(&l, "Doppia", "1", json!({}));
    volume(&l, "Dopia", "2", json!({}));
    let (a, b) = (series(&l, "Doppia"), series(&l, "Dopia"));
    l.put(&format!("/api/series/{b}"), json!({ "gruppo": "Mondo", "ciclo": "Uno", "volumi": 5 }));
    l.post("/api/series/merge", json!({ "tieni": a, "altri": [b] }));
    let s = l.get(&format!("/api/series/{a}/inside"));
    assert!(len(&s["elementi"]) == 2 && s["gruppo"] == "Mondo" && s["ciclo"] == "Uno" && s["volumi"] == 5, "{s}");
    let inner = l.post("/api/series", json!({ "nome": "Dentro", "parent_id": a }))["id"].as_i64().unwrap();
    assert!(!ids(&l.get("/api/series/tree")["items"]).contains(&inner));
    assert!(ids(&l.get("/api/series/tree?tutte=1")["items"]).contains(&inner));
}

// ---- loans -----------------------------------------------------------------------

#[test]
fn inside_a_series_the_order_is_the_one_it_has_there() {
    let l = lib();
    // each has a first series of its own: in «Tascabili» they stand by the number they have there
    l.book(json!({ "titolo": "Uno", "collana": "Zeta", "numero_serie": "9", "altre_collane": [{ "nome": "Tascabili", "numero_serie": "1" }] }));
    l.book(json!({ "titolo": "Due", "collana": "Tascabili", "numero_serie": "2" }));
    l.book(json!({ "titolo": "Tre", "collana": "Alfa", "numero_serie": "7", "altre_collane": [{ "nome": "Tascabili", "numero_serie": "3" }] }));
    let t = series(&l, "Tascabili");
    assert_eq!(l.titles(&format!("/api/books?collana={t}&sort=collana")), ["Uno", "Due", "Tre"]);
    assert_eq!(l.titles(&format!("/api/books?collana={t}&sort=collana&dir=desc")), ["Tre", "Due", "Uno"]);
    // in the whole collection each stands under its first series
    assert_eq!(l.titles("/api/books?sort=collana"), ["Tre", "Due", "Uno"]);
}

#[test]
fn a_loan_is_moved_on_and_keeps_its_history() {
    let l = lib();
    let (a, b, c) = (l.book(json!({ "titolo": "Primo" })), l.book(json!({ "titolo": "Secondo" })), l.book(json!({ "titolo": "Terzo" })));
    let lend = |b: i64, out: i64, due: Option<i64>| l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "contatto": "anna@example.org", "data_prestito": day(out), "data_scadenza": due.map(day) }))["id"].as_i64().unwrap();
    let (x, y, z) = (lend(a, -40, Some(-10)), lend(b, -5, Some(10)), lend(c, -5, None));
    let one = |i: i64| l.get(&format!("/api/loans/{i}"));
    assert_eq!((&one(x)["ritardo"], &one(x)["scaduto"], &one(x)["giorni"], &one(y)["ritardo"], &one(z)["ritardo"]), (&json!(10), &json!(1), &json!(40), &json!(0), &json!(0)));
    // two weeks further: from today for the late one, from its day for the other
    let r = l.post("/api/loans/renew", json!({ "ids": [x, y], "giorni": 14 }));
    assert_eq!(len(&r["rinnovati"]), 2);
    assert_eq!((one(x)["data_scadenza"].as_str().unwrap(), one(y)["data_scadenza"].as_str().unwrap()), (&*day(14), &*day(24)));
    assert_eq!((&one(x)["rinnovi"], &one(x)["storia"][0]["da"], &one(x)["storia"][0]["a"]), (&json!(1), &json!(day(-10)), &json!(day(14))));
    // changed by hand to a later day it is the same thing, to an earlier one it is a correction
    l.put(&format!("/api/loans/{x}"), json!({ "data_scadenza": day(20) }));
    l.put(&format!("/api/loans/{x}"), json!({ "data_scadenza": day(18) }));
    assert_eq!(one(x)["rinnovi"], 2);
    l.del(&format!("/api/loans/{y}/renewals"));
    assert_eq!((&one(y)["rinnovi"], &one(y)["data_scadenza"]), (&json!(0), &json!(day(10))));
    assert_eq!(l.no("POST", "/api/loans/renew", json!({ "ids": [y], "scadenza": day(3) })).0, 422);
    assert_eq!(l.no("POST", "/api/loans/renew", json!({ "ids": [y] })).0, 422);
    // one that is back is left out, and said
    l.post(&format!("/api/loans/{y}/return"), json!({}));
    let r = l.post("/api/loans/renew", json!({ "ids": [y, z], "scadenza": day(30) }));
    assert_eq!((len(&r["rinnovati"]), &r["saltati"][0]["id"]), (1, &json!(y)));
    assert_eq!(l.no("DELETE", &format!("/api/loans/{y}/renewals"), Value::Null).0, 409);
    l.post("/api/loans/reminded", json!({ "ids": [x, y] }));
    assert_eq!((&one(x)["sollecitato"], &one(y)["sollecitato"]), (&json!(day(0)), &Value::Null));
}

#[test]
fn the_loans_are_searched_without_minding_accents_and_capitals() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Élite" }));
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Émile Zola", "note": "È già suo" }));
    for q in ["élite", "elite", "ÉLITE", "émile", "EMILE z", "è già", "e gia"] { assert_eq!(len(&l.get(&format!("/api/loans?q={}", enc(q)))["items"]), 1, "{q}"); }
    assert_eq!(len(&l.get("/api/loans?q=elitz")["items"]), 0);
}

#[test]
fn who_waits_is_told_when_it_comes_back() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Atteso" }));
    let x = l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "data_scadenza": day(5) }))["id"].as_i64().unwrap();
    let wait = |who: &str| l.post("/api/bookings", json!({ "libro_id": b, "persona": who }))["id"].as_i64().unwrap();
    let (first, second) = (wait("Bruno"), wait("Carla"));
    assert_eq!(l.no("POST", "/api/bookings", json!({ "libro_id": b, "persona": "Anna" })).0, 422, "she has it");
    assert_eq!(l.no("POST", "/api/bookings", json!({ "libro_id": b, "persona": "bruno" })).0, 409, "once is enough");
    let queue = || l.get(&format!("/api/bookings?libro={b}"))["items"].as_array().unwrap().iter().map(|o| (o["persona"].as_str().unwrap().to_string(), o["posto"].as_i64().unwrap(), o["pronto"].as_i64().unwrap())).collect::<Vec<_>>();
    assert_eq!(queue(), [("Bruno".to_string(), 1, 0), ("Carla".to_string(), 2, 0)]);
    l.put("/api/bookings/order", json!({ "ids": [second] }));
    assert_eq!(queue()[0].0, "Carla");
    // the renewal says that somebody waits
    assert_eq!(l.post("/api/loans/renew", json!({ "ids": [x], "giorni": 7 }))["attesi"], json!(["Atteso"]));
    let r = l.post(&format!("/api/loans/{x}/return"), json!({}));
    assert_eq!(r["attesa"]["persona"], "Carla");
    assert_eq!(queue(), [("Carla".to_string(), 1, 1), ("Bruno".to_string(), 2, 0)]);
    // lent to her, she waits no more; a loan written by mistake and taken away puts her back in her place
    let y = l.post("/api/loans", json!({ "libro_id": b, "persona": "Carla" }))["id"].as_i64().unwrap();
    assert_eq!(queue(), [("Bruno".to_string(), 1, 0)]);
    l.del(&format!("/api/loans/{y}"));
    assert_eq!(queue()[0], ("Carla".to_string(), 1, 1));
    // given back and taken out of the history, she does not begin to wait again
    let y = l.post("/api/loans", json!({ "libro_id": b, "persona": "Carla" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/loans/{y}/return"), json!({}));
    l.del(&format!("/api/loans/{y}"));
    assert_eq!(queue(), [("Bruno".to_string(), 1, 1)]);
    l.put(&format!("/api/bookings/{first}"), json!({ "dal": day(3), "nota": "Per le vacanze" }));
    assert_eq!(queue()[0].2, 0, "wanted from a day that has not come");
    l.del(&format!("/api/bookings/{first}"));
    assert!(queue().is_empty());
    let w = l.book(json!({ "titolo": "Sogno", "is_desiderata": 1 }));
    assert_eq!(l.no("POST", "/api/bookings", json!({ "libro_id": w, "persona": "Bruno" })).0, 409);
}

#[test]
fn a_code_read_at_the_desk_tells_who_waits() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Atteso", "isbn13": "9788845292613" }));
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna" }));
    l.post("/api/bookings", json!({ "libro_id": b, "persona": "Bruno" }));
    let r = l.post("/api/desk", json!({ "codice": "9788845292613" }));
    assert!(r["tipo"] == "restituito" && r["attesa"]["persona"] == "Bruno", "{r}");
}

#[test]
fn people_who_become_one_keep_all_that_was_theirs() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    for (b, who) in [(a, "Anna"), (a, "Anna R."), (b, "Anna R.")] { l.post("/api/bookings", json!({ "libro_id": b, "persona": who })); }
    l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Anna R." }));
    let who = |n: &str| l.get("/api/people")["items"].as_array().unwrap().iter().find(|p| p["nome"] == n).unwrap()["id"].as_i64().unwrap();
    let (keep, other) = (who("Anna"), who("Anna R."));
    l.post("/api/people/merge", json!({ "tieni": keep, "altri": [other] }));
    assert_eq!(len(&l.get(&format!("/api/bookings?persona={keep}"))["items"]), 2);
    assert_eq!(len(&l.get(&format!("/api/borrowed?persona={keep}"))["items"]), 1);
    // somebody whose things are still here cannot be forgotten
    assert_eq!(l.no("DELETE", &format!("/api/people/{keep}"), Value::Null).0, 409);
    let x = l.get("/api/borrowed")["items"][0]["id"].clone();
    l.put(&format!("/api/borrowed/{x}"), json!({ "reso": day(0) }));
    l.del(&format!("/api/people/{keep}"));
    assert_eq!(l.get("/api/borrowed")["items"][0]["persona"], "Anna", "the name stays");
    assert_eq!(len(&l.get("/api/bookings")["items"]), 0);
}

#[test]
fn two_records_of_the_same_item_have_one_queue() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Stesso" })), l.book(json!({ "titolo": "Stesso" })));
    for (b, who) in [(a, "Anna"), (b, "Anna"), (b, "Bruno")] { l.post("/api/bookings", json!({ "libro_id": b, "persona": who })); }
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!(len(&l.get(&format!("/api/bookings?libro={a}"))["items"]), 2);
}

fn queue(l: &Lib, b: i64) -> Vec<(String, i64)> { l.get(&format!("/api/bookings?libro={b}"))["items"].as_array().unwrap().iter().map(|o| (o["persona"].as_str().unwrap().to_string(), o["posto"].as_i64().unwrap())).collect() }
fn place(who: &str, n: i64) -> (String, i64) { (who.into(), n) }

#[test]
fn nobody_stops_waiting_when_two_records_become_one() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Stesso" })), l.book(json!({ "titolo": "Stesso" })));
    let wait = |b: i64, who: &str, asked: i64| { let id = l.post("/api/bookings", json!({ "libro_id": b, "persona": who }))["id"].as_i64().unwrap(); l.0.db().execute("UPDATE main.prenotazioni SET giorno = ? WHERE id = ?", (day(asked), id)).unwrap(); };
    // Anna waited for the first record and had it: that wait is over, the one for the second is not
    wait(a, "Anna", -9);
    let x = l.post("/api/loans", json!({ "libro_id": a, "persona": "Anna" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/loans/{x}/return"), json!({}));
    for (b, who, asked) in [(a, "Carla", -5), (a, "Dario", -2), (b, "Bruno", -4), (b, "Anna", -3), (b, "Carla", -1)] { wait(b, who, asked); }
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    // each queue as it was, and of the two in front the one who asked first; who waited twice waits once
    assert_eq!(queue(&l, a), [place("Carla", 1), place("Bruno", 2), place("Anna", 3), place("Dario", 4)]);
    assert_eq!(l.0.db().query_row("SELECT count(*) FROM main.prenotazioni WHERE libro_id = ?", [b], |r| r.get::<_, i64>(0)).unwrap(), 0, "nothing stays with the record that goes");
}

#[test]
fn nobody_stops_waiting_when_two_names_become_one_person() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    let wait = |b: i64, who: &str| { l.post("/api/bookings", json!({ "libro_id": b, "persona": who })); };
    // under one name the wait ended with a loan, under the other it is still open
    wait(a, "Anna");
    let x = l.post("/api/loans", json!({ "libro_id": a, "persona": "Anna" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/loans/{x}/return"), json!({}));
    for (b, who) in [(a, "Bruno"), (a, "Anna R."), (b, "Anna R."), (b, "Carla"), (b, "Anna")] { wait(b, who); }
    let who = |n: &str| l.get("/api/people")["items"].as_array().unwrap().iter().find(|p| p["nome"] == n).unwrap()["id"].as_i64().unwrap();
    l.post("/api/people/merge", json!({ "tieni": who("Anna"), "altri": [who("Anna R.")] }));
    assert_eq!(queue(&l, a), [place("Bruno", 1), place("Anna", 2)]);
    // twice in the same queue: once, at the better of the two places
    assert_eq!(queue(&l, b), [place("Anna", 1), place("Carla", 2)]);
}

#[test]
fn what_is_of_others_has_its_own_list() {
    let l = lib();
    let x = l.post("/api/borrowed", json!({ "titolo": "Il suo", "autore": "Ada Neri", "persona": "Anna", "dal": day(-20), "entro": day(-2) }))["id"].clone();
    l.post("/api/borrowed", json!({ "titolo": "Altro", "persona": "Bruno" }));
    assert_eq!(l.no("POST", "/api/borrowed", json!({ "titolo": "Senza" })).0, 422);
    assert_eq!(l.no("POST", "/api/borrowed", json!({ "titolo": "Prima", "persona": "Anna", "dal": day(0), "entro": day(-1) })).0, 422);
    let v = l.get("/api/borrowed?stato=aperti")["items"].clone();
    assert!(len(&v) == 2 && v[0]["titolo"] == "Il suo" && v[0]["scaduto"] == 1);
    assert_eq!(l.get("/api/books")["total"], 0, "it is not in the collection");
    l.put(&format!("/api/borrowed/{x}"), json!({ "reso": day(0) }));
    assert_eq!((len(&l.get("/api/borrowed?stato=aperti")["items"]), len(&l.get("/api/borrowed?stato=chiusi")["items"])), (1, 1));
    l.del(&format!("/api/borrowed/{x}"));
    assert_eq!(l.no("DELETE", &format!("/api/borrowed/{x}"), Value::Null).0, 404);
}

#[test]
fn the_month_and_the_calendar_file_say_the_same_days() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Titolo, con; segni e un nome davvero molto lungo che non sta in una riga sola perché è così" })), l.book(json!({ "titolo": "Tornato" })));
    let x = l.post("/api/loans", json!({ "libro_id": a, "persona": "Anna", "data_prestito": "2025-03-02", "data_scadenza": "2025-03-31" }))["id"].clone();
    let y = l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "data_prestito": "2025-02-27", "data_scadenza": "2025-03-09" }))["id"].clone();
    l.post(&format!("/api/loans/{y}/return"), json!({ "data": "2025-03-05" }));
    l.post("/api/bookings", json!({ "libro_id": a, "persona": "Bruno", "dal": "2025-03-15" }));
    l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Carla", "dal": "2025-01-01", "entro": "2025-03-20" }));
    let v = l.get("/api/loans/calendar?mese=2025-03");
    let e: Vec<(String, String)> = v["eventi"].as_array().unwrap().iter().map(|e| (e["giorno"].as_str().unwrap()[8..].into(), e["tipo"].as_str().unwrap().into())).collect();
    let want: Vec<(String, String)> = [("02", "uscita"), ("05", "rientro"), ("15", "prenotazione"), ("20", "preso"), ("31", "scadenza")].map(|(a, b)| (a.into(), b.into())).into();
    assert_eq!(e, want);
    assert_eq!(v["eventi"][4]["prestito"], x);
    assert_eq!(l.no("GET", "/api/loans/calendar?mese=marzo", Value::Null).0, 422);
    let f = String::from_utf8(l.file("/api/export/loans?formato=ics")).unwrap();
    assert!(f.starts_with("BEGIN:VCALENDAR\r\n") && f.ends_with("END:VCALENDAR\r\n") && f.matches("BEGIN:VEVENT").count() == 3);
    assert!(f.split("\r\n").all(|l| l.len() <= 75 && !l.contains('\n')));
    let whole = f.replace("\r\n ", "");
    assert!(whole.contains("DTSTART;VALUE=DATE:20250331") && whole.contains("DTEND;VALUE=DATE:20250401") && whole.contains("SUMMARY:Scadenza: Titolo\\, con\\; segni") && whole.contains("perché è così (Anna)"), "{whole}");
}

#[test]
fn a_receipt_is_a_paper_with_a_sheet_for_each_person() {
    let l = lib();
    let mut all = vec![];
    for (t, who) in [("Uno", "Anna"), ("Due", "Anna"), ("Tre", "Bruno")] { let b = l.book(json!({ "titolo": t })); all.push(l.post("/api/loans", json!({ "libro_id": b, "persona": who, "data_scadenza": day(9), "note": "Con dedica" }))["id"].to_string()); }
    let f = l.file(&format!("/api/loans/receipt?ids={}", all.join(",")));
    assert!(f.starts_with(b"%PDF"));
    // a long one goes on over other sheets instead of falling off
    assert_eq!(l.no("GET", "/api/loans/receipt", Value::Null).0, 422);
    assert_eq!(l.no("GET", "/api/loans/receipt?ids=999", Value::Null).0, 404);
}

// ---- figures ---------------------------------------------------------------------

fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn ask(q: &Value) -> String { q.as_object().unwrap().iter().map(|(k, v)| format!("&{k}={}", enc(&v.as_str().map(String::from).unwrap_or_else(|| v.to_string())))).collect() }

#[test]
fn every_number_of_the_collection_is_what_a_click_finds() {
    let l = lib();
    let room = l.post("/api/shelves", json!({ "nome": "Studio" }))["id"].clone();
    let shelf = l.post("/api/shelves", json!({ "nome": "Libreria", "parent_id": room }))["id"].clone();
    let genre = l.get("/api/genres")["items"].as_array().unwrap().iter().find(|g| !g["parent_id"].is_null()).unwrap()["id"].clone();
    for (n, b) in [
        json!({ "lingua": "italiano, inglese", "anno_pubblicazione": 1984, "classificazione_dewey": "853.914", "genere_id": genre, "posizione_id": shelf, "data_acquisizione": "2024-05-03", "prezzo": 10.5, "autori": [{ "nome": "Ada Neri" }, { "nome": "Bea Blu", "ruolo": "traduttore" }], "editori": [{ "nome": "Alfa" }] }),
        json!({ "lingua": "italiano", "anno_pubblicazione": 1989, "posizione_id": room, "data_acquisizione": "2024-06-01", "prezzo": 4, "autori": [{ "nome": "Bea Blu" }, { "nome": "Ada Neri", "ruolo": "curatore" }], "copie_totali": 2 }),
        json!({ "tipo_media": "vinile", "anno_pubblicazione": 2001, "data_acquisizione": "2023-01-31", "stato_lettura": "letto", "autori": [{ "nome": "Ciro Verdi" }] }),
        json!({ "tipo_media": "dvd", "isbn13": null }), json!({ "isbn13": "9788845292613" }), json!({ "is_desiderata": 1, "lingua": "italiano", "anno_pubblicazione": 1985 }),
    ].into_iter().enumerate() { let mut b = b; b["titolo"] = json!(format!("Libro {n}")); l.book(b); }
    let mut seen = 0;
    for period in ["", "&entrati_da=2024-01-01&entrati_a=2024-12-31", "&media=libro"] {
        let s = l.get(&format!("/api/stats/collection?x=1{period}"));
        assert_eq!(s["totali"]["titoli"], l.get(&format!("/api/books?desiderata=0{period}"))["total"]);
        let mut rows: Vec<Value> = vec![];
        for k in ["tipi", "stati", "generi", "dewey", "lingue", "decenni", "editori", "autori", "scaffali"] { rows.extend(s[k]["righe"].as_array().unwrap().clone()); if !s[k]["senza"].is_null() { rows.push(s[k]["senza"].clone()); } }
        for k in ["schede", "arrivi_anno", "arrivi_mese"] { rows.extend(s[k].as_array().unwrap().clone()); }
        for x in rows {
            // the days of a row stand in the place of the ones of the page
            let mut q = String::from("/api/books?desiderata=0");
            for p in period.split('&').filter(|p| !p.is_empty() && x["q"].get(p.split('=').next().unwrap()).is_none()) { q += &format!("&{p}"); }
            q += &ask(&x["q"]);
            assert_eq!(l.get(&q)["total"], x["n"], "{period} {x}");
            seen += 1;
        }
    }
    assert!(seen > 60, "{seen}");
    let s = l.get("/api/stats/collection");
    assert_eq!((&s["totali"]["speso"], &s["totali"]["con_prezzo"], l.get("/api/books?desiderata=0&con_prezzo=1")["total"].clone()), (&json!(14.5), &json!(2), json!(2)));
    assert_eq!(s["arrivi_anno"].as_array().unwrap().iter().find(|x| x["nome"] == "2024").unwrap()["speso"], 14.5);
    assert_eq!(s["autori"]["righe"].as_array().unwrap().iter().filter(|a| a["nome"] == "Bea Blu").count(), 1);
    // the number beside each author in the older figures is the same as well
    for a in l.get("/api/stats")["autori"].as_array().unwrap() { assert_eq!(l.get(&format!("/api/books?desiderata=0&autore={}", a["id"]))["total"], a["n"]); }
    let f = String::from_utf8(l.file("/api/export/stats")).unwrap();
    assert!(f.contains("sezione;voce;numero;importo") && f.contains("autori;Ada Neri;2;") && f.contains("arrivi_anno;2024;2;14.5"), "{f}");
    assert!(l.file("/api/export/stats?formato=xlsx").starts_with(b"PK"));
}

#[test]
fn what_came_in_around_midnight_came_in_on_the_day_of_this_house() {
    use chrono::TimeZone as _;
    let l = lib();
    // the file writes the time of Greenwich: a library east or west of it has the new year at another hour
    for (t, (y, m, d, h)) in [("Capodanno", (2026, 1, 1, 0)), ("San Silvestro", (2025, 12, 31, 23))] {
        let at = chrono::Local.with_ymd_and_hms(y, m, d, h, 30, 0).unwrap().naive_utc().format("%Y-%m-%d %H:%M:%S").to_string();
        let b = l.book(json!({ "titolo": t }));
        l.0.db().execute("UPDATE main.libri SET created_at = ? WHERE id = ?", (at, b)).unwrap();
    }
    assert_eq!(l.titles("/api/books?entrati_da=2026-01-01&entrati_a=2026-01-01"), ["Capodanno"]);
    assert_eq!(l.titles("/api/books?entrati_da=2025-12-31&entrati_a=2025-12-31"), ["San Silvestro"]);
    let years: Vec<(Value, Value)> = l.get("/api/stats/collection")["arrivi_anno"].as_array().unwrap().iter().map(|x| (x["nome"].clone(), x["n"].clone())).collect();
    assert_eq!(years, [(json!("2025"), json!(1)), (json!("2026"), json!(1))]);
}

#[test]
fn every_number_of_the_loans_is_what_a_click_finds() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due", "tipo_media": "dvd" })));
    for (b, who, from, due, back) in [(a, "Anna", "2024-01-01", "2024-01-31", Some("2024-01-11")), (a, "Bruno", "2024-02-01", "2024-02-10", Some("2024-03-02")), (b, "Anna", "2024-02-20", "2024-03-01", None)] {
        let x = l.post("/api/loans", json!({ "libro_id": b, "persona": who, "data_prestito": from, "data_scadenza": due }))["id"].clone();
        if let Some(d) = back { l.post(&format!("/api/loans/{x}/return"), json!({ "data": d })); }
    }
    for period in ["", "&dal=2024-02-01&al=2024-12-31"] {
        let s = l.get(&format!("/api/stats/loans?x=1{period}"));
        let t = &s["totali"];
        for (k, q) in [("n", ""), ("aperti", "&stato=aperti"), ("scaduti", "&stato=scaduti"), ("chiusi", "&stato=chiusi"), ("tardi", "&stato=tardi")] { assert_eq!(json!(len(&l.get(&format!("/api/loans?x=1{period}{q}"))["items"])), t[k], "{period} {k}"); }
        for x in s["mesi"].as_array().unwrap().iter().chain(["titoli", "persone", "tipi"].iter().flat_map(|k| s[*k]["righe"].as_array().unwrap())) {
            let mut q = String::from("/api/loans?x=1");
            for p in period.split('&').filter(|p| !p.is_empty() && x["q"].get(p.split('=').next().unwrap()).is_none()) { q += &format!("&{p}"); }
            assert_eq!(json!(len(&l.get(&(q + &ask(&x["q"])))["items"])), x["n"], "{period} {x}");
        }
    }
    let s = l.get("/api/stats/loans");
    assert_eq!((&s["totali"]["durata"], &s["totali"]["tardi"], &s["titoli"]["righe"][0]["nome"], &s["persone"]["righe"][0]["nome"]), (&json!(20.0), &json!(1), &json!("Uno"), &json!("Anna")));
    // the spreadsheet of the loans asks the same questions
    let f = String::from_utf8(l.file("/api/export/loans?stato=tardi")).unwrap();
    assert!(f.contains("Bruno") && !f.contains("Anna"), "{f}");
    // an item in the bin takes its loans out of the figures too
    l.del(&format!("/api/books/{a}"));
    assert_eq!(l.get("/api/stats/loans")["totali"]["n"], 1);
}

#[test]
fn a_backup_brings_back_the_renewals_the_queue_and_what_is_of_others() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno", "collana": "Saga" }));
    let x = l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "data_scadenza": day(1) }))["id"].clone();
    l.post("/api/loans/renew", json!({ "ids": [x], "giorni": 5 }));
    l.post("/api/bookings", json!({ "libro_id": b, "persona": "Bruno" }));
    l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Carla" }));
    l.put(&format!("/api/series/{}", series(&l, "Saga")), json!({ "ciclo": "Primo" }));
    let zip = l.file("/api/backup");
    let new = lib();
    assert!(matches!(new.0.handle(Req::new("POST", "/api/restore", zip)), Reply::Json(200, _)));
    assert_eq!(new.get(&format!("/api/loans/{x}"))["rinnovi"], 1);
    assert_eq!((len(&new.get("/api/bookings")["items"]), len(&new.get("/api/borrowed")["items"])), (1, 1));
    assert_eq!(new.get(&format!("/api/series/{}", series(&new, "Saga")))["ciclo"], "Primo");
    // gone for good, an item takes its queue along
    let y = new.get("/api/loans?stato=aperti")["items"][0]["id"].clone();
    new.post(&format!("/api/loans/{y}/return"), json!({}));
    new.del(&format!("/api/books/{b}"));
    assert_eq!(len(&new.get("/api/bookings")["items"]), 0);
    new.post(&format!("/api/books/{b}/restore"), json!({}));
    assert_eq!(len(&new.get("/api/bookings")["items"]), 1);
}

#[test]
fn a_copy_at_home_is_ready_for_who_asks() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Due copie", "copie_totali": 2 }));
    l.post("/api/bookings", json!({ "libro_id": b, "persona": "Anna" }));
    let v = l.get(&format!("/api/bookings?libro={b}"))["items"][0].clone();
    assert_eq!(v["pronto"], 1, "two copies at home");
    l.post("/api/loans", json!({ "libro_id": b, "persona_id": v["persona_id"] }));
    assert_eq!(len(&l.get("/api/bookings")["items"]), 0);
}

#[test]
fn the_reference_index_can_identify_gaps_without_claiming_an_unknown_total() {
    let l = lib();
    volume(&l, "Indice", "1", json!({}));
    volume(&l, "Indice", "3", json!({}));
    let path = format!("/api/series/{}", series(&l, "Indice"));
    let inside = format!("{path}/inside");
    let estimated = l.get(&inside);
    assert_eq!(estimated["mancano"], json!([2]));
    assert_eq!(estimated["stima"], true);
    assert!(estimated["numeri"].is_null());
    let index = "1 Alba\n2 La notte\n3 Giorno\n-4\n5 Sera";
    l.put(&path, json!({ "indice_volumi": index, "volumi": 5 }));
    assert_eq!(l.no("PUT", &path, json!({ "indice_volumi": "2 primo\n2 secondo" })).0, 422);
    assert_eq!(l.no("PUT", &path, json!({ "volumi": 4 })).0, 422);
    let known = l.get(&inside);
    assert_eq!(known["numeri"], 4);
    assert_eq!(known["stima"], false);
    assert_eq!(known["mancano"], json!([2,5]));
    assert_eq!(known["titoli_mancanti"]["2"], "La notte");
    let wishes = l.post(&format!("{path}/wishes"), json!({ "numeri": [2,2,4,5] }));
    assert_eq!(len(&wishes["ids"]), 2);
    assert_eq!(l.get(&format!("/api/books/{}", wishes["ids"][0]))["titolo"], "La notte");
    assert_eq!(l.get(&inside)["desiderati"], json!([2,5]));
}

#[test]
fn a_decimal_number_is_a_special_and_large_gaps_are_not_lost() {
    let l = lib();
    volume(&l, "Voci", "2.5", json!({}));
    volume(&l, "Voci", "3–4", json!({}));
    let path = format!("/api/series/{}", series(&l, "Voci"));
    l.put(&path, json!({ "volumi": 250, "indice_volumi": "-1\n250 Fine" }));
    let v = l.get(&format!("{path}/inside"));
    assert_eq!(v["mancano"][0], 2);
    assert_eq!(v["presenti"], 2);
    assert_eq!(v["mancano"].as_array().unwrap().last().unwrap(), 250);
    assert_eq!(v["titoli_mancanti"]["250"], "Fine");
}
