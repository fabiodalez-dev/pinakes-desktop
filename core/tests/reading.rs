//! Sittings, the timer, the pace of who reads, how long is left, and the figures of the years.
mod common;
use common::*;
use pinakes_core::db;
use serde_json::{json, Value};

fn at(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}")) }
fn diary(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}/diary")) }
fn sit(l: &Lib, id: i64, b: Value) -> i64 { l.post(&format!("/api/books/{id}/sessions"), b)["id"].as_i64().unwrap() }

#[test]
fn a_sitting_moves_the_bookmark_and_counts_what_went_by() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Lungo", "numero_pagine": 200 }));
    sit(&l, id, json!({ "giorno": "2026-03-01", "arrivo": "30", "minuti": "45" }));
    let b = at(&l, id);
    assert!(b["pagina_corrente"] == 30 && b["stato_lettura"] == "in_lettura" && b["date_started"] == "2026-03-01", "{b}");
    let s = sit(&l, id, json!({ "giorno": "2026-03-02", "arrivo": 50, "nota": "in treno" }));
    let d = diary(&l, id);
    assert_eq!((&d["sedute"][0]["pagine"], &d["sedute"][0]["minuti"], &d["sedute"][0]["nota"], &d["sedute"][1]["pagine"]), (&json!(20), &Value::Null, &json!("in treno"), &json!(30)));
    // corrected by hand: what is not named stays, and the bookmark is not touched
    l.put(&format!("/api/sessions/{s}"), json!({ "minuti": 25 }));
    let d = diary(&l, id)["sedute"][0].clone();
    assert!(d["pagine"] == 20 && d["minuti"] == 25 && d["giorno"] == "2026-03-02" && at(&l, id)["pagina_corrente"] == 50, "{d}");
    // the last page ends the book
    sit(&l, id, json!({ "giorno": "2026-03-04", "arrivo": 200 }));
    let b = at(&l, id);
    assert!(b["stato_lettura"] == "letto" && b["date_read"] == "2026-03-04", "{b}");
    l.del(&format!("/api/sessions/{s}"));
    assert_eq!(diary(&l, id)["sedute"].as_array().unwrap().len(), 2);
    assert_eq!(l.no("DELETE", &format!("/api/sessions/{s}"), Value::Null).0, 404);
}

#[test]
fn a_sitting_says_something_and_something_possible() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Libro" }));
    let to = format!("/api/books/{id}/sessions");
    for wrong in [json!({}), json!({ "pagine": 0, "minuti": "" }), json!({ "pagine": -3 }), json!({ "minuti": 1441 }), json!({ "minuti": "tanti" }), json!({ "pagine": 5, "giorno": "2026-02-31" })] {
        assert_eq!(l.no("POST", &to, wrong.clone()).0, 422, "{wrong}");
    }
    let wish = l.book(json!({ "titolo": "Sogno", "is_desiderata": 1 }));
    assert_eq!(l.no("POST", &format!("/api/books/{wish}/sessions"), json!({ "pagine": 5 })).0, 409);
    assert_eq!(l.no("POST", "/api/books/999/sessions", json!({ "pagine": 5 })).0, 404);
}

#[test]
fn where_one_is_said_by_page_percentage_or_minute() {
    let l = lib();
    let id = l.book(json!({ "titolo": "E-book", "numero_pagine": 300, "stato_lettura": "in_lettura", "pagina_corrente": 150 }));
    let to = format!("/api/books/{id}");
    assert_eq!(l.get(&to)["avanzamento_in"], "pagine");
    // the same point, said in another way
    assert_eq!(l.put(&to, json!({ "avanzamento_in": "percento" }))["pagina_corrente"], 50);
    assert_eq!(l.no("PUT", &to, json!({ "pagina_corrente": 101 })).0, 422);
    assert_eq!(l.no("PUT", &to, json!({ "avanzamento_in": "righe" })).0, 422);
    sit(&l, id, json!({ "arrivo": 60, "minuti": 30 }));
    assert_eq!((&at(&l, id)["pagina_corrente"], &diary(&l, id)["sedute"][0]["pagine"]), (&json!(60), &json!(30)));
    assert_eq!(l.put(&to, json!({ "avanzamento_in": "pagine" }))["pagina_corrente"], 180);
    let audio = l.book(json!({ "titolo": "Voce", "tipo_media": "audiolibro", "durata_minuti": 600, "avanzamento_in": "minuti", "stato_lettura": "in_lettura" }));
    sit(&l, audio, json!({ "arrivo": 90 }));
    let d = diary(&l, audio);
    assert!(d["sedute"][0]["minuti"] == 90 && d["sedute"][0]["pagine"].is_null() && d["tempo"]["resta"] == 510, "{d}");
}

#[test]
fn the_pace_is_a_guess_until_there_is_a_real_one() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Da leggere", "numero_pagine": 400 }));
    let t = diary(&l, id)["tempo"].clone();
    assert!(t["totale"] == 600 && t["resta"] == 600 && t["stimato"] == true && t["pagine_ora"] == 40.0, "{t}");
    let other = l.book(json!({ "titolo": "Altro", "numero_pagine": 100 }));
    // a sitting without minutes says nothing about the pace, and ten minutes are too few
    sit(&l, other, json!({ "pagine": 50 }));
    sit(&l, other, json!({ "pagine": 10, "minuti": 10 }));
    assert_eq!(diary(&l, id)["tempo"]["stimato"], true);
    sit(&l, other, json!({ "pagine": 10, "minuti": 30 }));
    let t = diary(&l, id)["tempo"].clone();
    // twenty pages in forty minutes: thirty an hour
    assert!(t["stimato"] == false && t["pagine_ora"] == 30.0 && t["totale"] == 800 && t["qui"] == false, "{t}");
    l.put(&format!("/api/books/{id}"), json!({ "stato_lettura": "in_lettura", "pagina_corrente": 300 }));
    assert_eq!(diary(&l, id)["tempo"]["resta"], 200);
    // this one goes faster than the others: a hundred pages in fifty minutes
    sit(&l, id, json!({ "pagine": 100, "minuti": 50 }));
    let t = diary(&l, id)["tempo"].clone();
    assert!(t["qui"] == true && t["pagine_ora"] == 120.0 && t["resta"] == 50, "{t}");
    let none = l.book(json!({ "titolo": "Senza pagine" }));
    assert!(diary(&l, none)["tempo"]["totale"].is_null());
}

#[test]
fn what_fits_in_the_hours_there_are() {
    let l = lib();
    l.book(json!({ "titolo": "Breve", "numero_pagine": 80 }));
    l.book(json!({ "titolo": "Lungo", "numero_pagine": 800 }));
    l.book(json!({ "titolo": "Quasi finito", "numero_pagine": 800, "stato_lettura": "in_lettura", "pagina_corrente": 790 }));
    l.book(json!({ "titolo": "Film", "tipo_media": "dvd", "durata_minuti": 110 }));
    l.book(json!({ "titolo": "Chissà" }));
    assert_eq!(l.titles("/api/books?ore=2&sort=titolo"), ["Breve", "Film", "Quasi finito"]);
    assert_eq!(l.titles("/api/books?ore=1,9&sort=titolo"), ["Film", "Quasi finito"]);
    assert_eq!(l.titles("/api/books?ore=20&sort=titolo"), ["Breve", "Film", "Lungo", "Quasi finito"]);
    assert_eq!(l.get("/api/overview?ore=2")["totali"]["libri"], 3);
    for wrong in ["0", "-1", "tre", "NaN"] { assert_eq!(l.no("GET", &format!("/api/books?ore={wrong}"), Value::Null).0, 422, "{wrong}"); }
}

#[test]
fn the_timer_goes_on_by_itself_and_stops_with_the_sitting() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    assert!(l.get("/api/timer")["cronometro"].is_null());
    assert_eq!(l.no("POST", "/api/timer", json!({ "azione": "pausa" })).0, 404);
    let t = l.post("/api/timer", json!({ "azione": "avvia", "libro_id": a }))["cronometro"].clone();
    assert!(t["corre"] == true && t["libro"]["titolo"] == "Uno", "{t}");
    assert_eq!(l.no("POST", "/api/timer", json!({ "azione": "avvia", "libro_id": b })).0, 409);
    // begun half an hour ago
    let mut kept: Value = serde_json::from_str(&db::setting(&l.0.db(), "cronometro").unwrap().unwrap()).unwrap();
    kept["da"] = json!(kept["da"].as_i64().unwrap() - 1800);
    db::set_setting(&l.0.db(), "cronometro", &kept.to_string()).unwrap();
    let t = l.post("/api/timer", json!({ "azione": "pausa" }))["cronometro"].clone();
    assert!(t["corre"] == false && (1800..1860).contains(&t["secondi"].as_i64().unwrap()), "{t}");
    assert_eq!(l.post("/api/timer", json!({ "azione": "riprendi" }))["cronometro"]["corre"], true);
    // a sitting of another item leaves it alone
    sit(&l, b, json!({ "minuti": 5, "cronometro": 1 }));
    assert!(!l.get("/api/timer")["cronometro"].is_null());
    sit(&l, a, json!({ "minuti": 30, "cronometro": 1 }));
    assert!(l.get("/api/timer")["cronometro"].is_null());
    // an item gone to the bin has no timer
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": b }));
    l.del(&format!("/api/books/{b}"));
    assert!(l.get("/api/timer")["cronometro"].is_null());
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": a }));
}

#[test]
fn sittings_follow_a_copy_a_merge_and_the_bin() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Doppio", "numero_pagine": 100 })), l.book(json!({ "titolo": "Doppio", "stato_lettura": "in_lettura", "avanzamento_in": "percento", "pagina_corrente": 40 })));
    sit(&l, a, json!({ "pagine": 5, "giorno": "2026-01-01" }));
    sit(&l, b, json!({ "minuti": 7, "giorno": "2026-01-02" }));
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    let v = at(&l, a);
    assert!(v["pagina_corrente"] == 40 && v["avanzamento_in"] == "percento", "{v}");
    assert_eq!(diary(&l, a)["sedute"].as_array().unwrap().len(), 2);
    l.del(&format!("/api/books/{a}"));
    l.post(&format!("/api/books/{a}/restore"), json!({}));
    let was = diary(&l, a);
    // the whole library in another computer, where a timer of its own is left as it is found
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": a }));
    let (copy, other) = (l.file("/api/backup"), lib());
    assert_eq!(other.send("/api/restore", &copy).0, 200);
    assert_eq!(diary(&other, a), was);
    assert!(other.get("/api/timer")["cronometro"].is_null());
    // the sheet carries the point reached, with what it counts
    let (sheet, third) = (l.file("/api/export?formato=completo"), lib());
    assert_eq!(third.send("/api/import?esegui=1", &sheet).0, 200);
    let v = third.get("/api/books")["items"][0].clone();
    assert!(v["pagina_corrente"] == 40 && v["avanzamento_in"] == "percento", "{v}");
}

#[test]
fn the_years_in_figures() {
    let l = lib();
    let g = l.post("/api/genres", json!({ "nome": "Saggi" }))["id"].clone();
    let sub = l.post("/api/genres", json!({ "nome": "Storia", "parent_id": g }))["id"].clone();
    let a = l.book(json!({ "titolo": "A", "autori": [{ "nome": "Ada Neri" }], "genere_id": sub, "stato_lettura": "letto", "date_started": "2025-03-01", "date_read": "2025-03-10" }));
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2026-01-01", "fine": "2026-01-04" }));
    l.book(json!({ "titolo": "B", "autori": [{ "nome": "Ada Neri" }], "stato_lettura": "abbandonato", "date_started": "2026-02-01" }));
    for (d, p, m) in [("2026-01-01", 10, 20), ("2026-01-04", 20, 40), ("2026-01-05", 5, 10), ("2025-12-31", 9, 9)] { sit(&l, a, json!({ "giorno": d, "pagine": p, "minuti": m })); }
    let f = l.get("/api/stats/reading?anno=2026");
    assert_eq!(f["storia"], json!([{ "mese": "2025-03", "finiti": 1, "lasciati": 0 }, { "mese": "2026-01", "finiti": 1, "lasciati": 0 }, { "mese": "2026-02", "finiti": 0, "lasciati": 1 }]));
    // the first of January 2026 is a Thursday: its week ends on Sunday the fourth
    assert_eq!(f["settimane"], json!([{ "n": 1, "dal": "2026-01-01", "pagine": 30, "minuti": 60 }, { "n": 2, "dal": "2026-01-05", "pagine": 5, "minuti": 10 }]));
    assert_eq!((&f["autori"][0]["nome"], &f["autori"][0]["anni"]), (&json!("Ada Neri"), &json!({ "2025": 1, "2026": 1 })));
    assert_eq!((&f["generi"][0]["nome"], &f["generi"][0]["n"]), (&json!("Saggi"), &json!(2)));
    let r = &f["ritmo"];
    assert!(r["giorni"] == 3 && r["pagine"] == 35 && r["minuti"] == 70 && r["giorni_libro"] == 4.0 && r["stimato"] == false, "{r}");
    let none = lib().get("/api/stats/reading?anno=2026");
    assert!(none["storia"] == json!([]) && none["settimane"] == json!([]) && none["ritmo"]["mie"].is_null(), "{none}");
}
