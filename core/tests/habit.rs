//! The habit of reading: so much a day, the days in a row, the last weeks, the sittings behind every number,
//! and the reminder of the evening. The day is given, so that midnight can be crossed in a test.
mod common;
use chrono::{NaiveDate, NaiveDateTime};
use common::*;
use pinakes_core::{reading, readers};
use serde_json::{json, Value};
use std::time::Instant;

fn d(s: &str) -> NaiveDate { s.parse().unwrap() }
fn at(s: &str) -> NaiveDateTime { NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap() }
fn sit(l: &Lib, id: i64, b: Value) -> i64 { l.post(&format!("/api/books/{id}/sessions"), b)["id"].as_i64().unwrap() }
fn pages(l: &Lib, id: i64, day: &str, n: i64) { sit(l, id, json!({ "giorno": day, "pagine": n })); }
fn habit(l: &Lib, day: &str) -> Value { reading::habit(&l.0.db(), d(day)).unwrap() }
fn aim(l: &Lib, day: &str, b: Value) { reading::aim(&l.0.db(), &b, d(day)).unwrap() }
fn run(n: i64, from: &str, to: &str) -> Value { json!({ "giorni": n, "dal": from, "al": to }) }
fn long(l: &Lib) -> i64 { l.book(json!({ "titolo": "Lungo", "numero_pagine": 900 })) }
fn person(l: &Lib, name: &str) -> i64 { l.post("/api/readers", json!({ "nome": name }))["id"].as_i64().unwrap() }
fn sits(l: &Lib, who: Option<i64>) { l.put("/api/readers/now", json!({ "id": who })); }

#[test]
fn every_minute_of_a_day_is_counted_once_whoever_wrote_it() {
    let l = lib();
    let paper = long(&l);
    sit(&l, paper, json!({ "pagine": 20, "minuti": 30 }));
    // the reader of a digital book writes its minutes by itself: one sitting for the day
    let b = l.book(json!({ "titolo": "Pinocchio", "numero_pagine": 200 }));
    let f = format!("/api/digital/{}", l.post("/api/digital", json!({ "libro_id": b, "percorso": fixtures().join("pinocchio.epub") }))["id"]);
    let beat = || { l.put(&format!("{f}/place"), json!({ "punto": { "parte": 1, "da": 7 }, "fatto": 0.3, "secondi": 30 })); };
    for _ in 0..10 { beat(); }
    let h = l.get("/api/reading/habit");
    assert_eq!((&h["oggi"]["pagine"], &h["oggi"]["minuti"], &h["letto"]), (&json!(20), &json!(35), &json!(true)), "{h}");
    // while the timer goes for that item the minutes are the timer's: the reader adds none
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": b }));
    for _ in 0..10 { beat(); }
    assert_eq!(l.get("/api/reading/habit")["oggi"]["minuti"], 35);
    sit(&l, b, json!({ "minuti": 10, "cronometro": 1 }));
    let h = l.get("/api/reading/habit");
    assert_eq!(h["oggi"]["minuti"], 45, "{h}");
    // the number is the one of the sittings it leads to
    let s = l.get(&format!("/api/sessions?giorno={}", h["oggi"]["giorno"].as_str().unwrap()));
    assert_eq!((&s["total"], &s["pagine"], &s["minuti"], &s["giorni"]), (&json!(3), &json!(20), &json!(45), &json!(1)), "{s}");
}

#[test]
fn the_days_in_a_row_hold_until_today_is_over_and_a_day_missed_begins_again() {
    let l = lib();
    let b = long(&l);
    let h = habit(&l, "2026-03-03");
    assert!(h["letto"] == false && h["meta"].is_null() && h["serie"] == json!({ "giorni": 0, "dal": null, "al": null }) && h["record"]["giorni"] == 0 && h["giorni"] == json!([]), "{h}");
    for day in ["2026-03-01", "2026-03-02", "2026-03-03"] { pages(&l, b, day, 10); }
    assert_eq!(habit(&l, "2026-03-03")["serie"], run(3, "2026-03-01", "2026-03-03"));
    // past midnight nothing is read yet: the run is still there, and waits for the day
    let h = habit(&l, "2026-03-04");
    assert_eq!(h["serie"], run(3, "2026-03-01", "2026-03-03"));
    assert_eq!(h["oggi"], json!({ "giorno": "2026-03-04", "pagine": 0, "minuti": 0, "fatto": 0, "circa": false, "manca": null, "conta": false }));
    // a day went by without a page: a new number, and the longest stays with its dates
    let h = habit(&l, "2026-03-05");
    assert_eq!((&h["serie"], &h["record"]), (&json!({ "giorni": 0, "dal": null, "al": null }), &run(3, "2026-03-01", "2026-03-03")));
    pages(&l, b, "2026-03-05", 2);
    assert_eq!(habit(&l, "2026-03-05")["serie"], run(1, "2026-03-05", "2026-03-05"));
    // what is written for tomorrow is not read yet
    pages(&l, b, "2026-03-06", 2);
    let h = habit(&l, "2026-03-05");
    assert!(h["serie"] == run(1, "2026-03-05", "2026-03-05") && h["al"] == "2026-03-05" && h["giorni"].as_array().unwrap().len() == 4, "{h}");
    assert_eq!(habit(&l, "2026-03-06")["serie"], run(2, "2026-03-05", "2026-03-06"));
    // of two runs as long as each other the record is the later one
    pages(&l, b, "2026-03-07", 2);
    assert_eq!(habit(&l, "2026-03-07")["record"], run(3, "2026-03-05", "2026-03-07"));
    // two sittings of a day are one day
    pages(&l, b, "2026-03-07", 2);
    let h = habit(&l, "2026-03-07");
    assert!(h["serie"]["giorni"] == 3 && h["oggi"]["pagine"] == 4, "{h}");
}

#[test]
fn with_a_goal_a_day_counts_when_it_is_reached_and_is_judged_by_the_goal_it_had() {
    let l = lib();
    let b = long(&l);
    pages(&l, b, "2026-02-28", 5);
    aim(&l, "2026-03-01", json!({ "unita": "pagine", "quanto": 20 }));
    for (day, n) in [("2026-03-01", 25), ("2026-03-02", 10), ("2026-03-03", 20), ("2026-03-04", 12)] { pages(&l, b, day, n); }
    let h = habit(&l, "2026-03-04");
    assert_eq!((&h["meta"], &h["unita"]), (&json!({ "unita": "pagine", "quanto": 20 }), &json!("pagine")));
    assert_eq!(h["oggi"], json!({ "giorno": "2026-03-04", "pagine": 12, "minuti": 0, "fatto": 12, "circa": false, "manca": 8, "conta": false }));
    // today is not over: the run is the one that reached yesterday
    assert_eq!(h["serie"], run(1, "2026-03-03", "2026-03-03"));
    // before there was a goal a day counts when something was read; the 2nd, ten pages of twenty, does not
    assert_eq!(h["record"], run(2, "2026-02-28", "2026-03-01"));
    assert_eq!(h["giorni"].as_array().unwrap().iter().map(|x| x["conta"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, false, true, false]);
    pages(&l, b, "2026-03-04", 8);
    let h = habit(&l, "2026-03-04");
    assert!(h["oggi"]["manca"] == 0 && h["oggi"]["conta"] == true && h["serie"] == run(2, "2026-03-03", "2026-03-04"), "{h}");
    // a higher goal from the 5th: the days before keep the one they had
    aim(&l, "2026-03-05", json!({ "unita": "pagine", "quanto": 30 }));
    pages(&l, b, "2026-03-05", 25);
    let h = habit(&l, "2026-03-05");
    assert!(h["meta"]["quanto"] == 30 && h["oggi"]["manca"] == 5 && h["serie"] == run(2, "2026-03-03", "2026-03-04"), "{h}");
    pages(&l, b, "2026-03-05", 5);
    assert_eq!(habit(&l, "2026-03-05")["serie"], run(3, "2026-03-03", "2026-03-05"));
    // changed again within the day: the day has the last one
    aim(&l, "2026-03-05", json!({ "unita": "pagine", "quanto": 40 }));
    let h = habit(&l, "2026-03-05");
    assert!(h["oggi"]["manca"] == 10 && h["serie"] == run(2, "2026-03-03", "2026-03-04"), "{h}");
    aim(&l, "2026-03-05", json!({ "unita": "pagine", "quanto": 30 }));
    assert_eq!(habit(&l, "2026-03-05")["serie"], run(3, "2026-03-03", "2026-03-05"));
    // the goal put away: from that day a page is enough, and the days of the goal are not judged again
    aim(&l, "2026-03-06", json!({ "quanto": "" }));
    pages(&l, b, "2026-03-06", 1);
    let h = habit(&l, "2026-03-06");
    assert!(h["meta"].is_null() && h["oggi"]["manca"].is_null() && h["serie"] == run(4, "2026-03-03", "2026-03-06") && h["record"] == run(4, "2026-03-03", "2026-03-06"), "{h}");
    // through the door, with the day of the computer; what makes no sense is refused
    let h = l.put("/api/reading/habit", json!({ "unita": "minuti", "quanto": "45", "promemoria": "21:30" }));
    assert!(h["meta"] == json!({ "unita": "minuti", "quanto": 45 }) && h["promemoria"] == "21:30", "{h}");
    // the hour alone leaves the goal where it was, and the goal alone the hour
    assert_eq!(l.put("/api/reading/habit", json!({ "promemoria": "7:05" }))["meta"]["quanto"], 45);
    let h = l.put("/api/reading/habit", json!({ "unita": "pagine", "quanto": 10 }));
    assert!(h["promemoria"] == "07:05" && h["meta"]["unita"] == "pagine", "{h}");
    assert!(l.put("/api/reading/habit", json!({ "promemoria": "" }))["promemoria"].is_null());
    for wrong in [json!({ "unita": "capitoli", "quanto": 3 }), json!({ "unita": "minuti", "quanto": 1441 }), json!({ "unita": "pagine", "quanto": -1 }), json!({ "quanto": "tante" }), json!({ "promemoria": "25:00" }), json!({ "promemoria": "sera" })] {
        assert_eq!(l.no("PUT", "/api/reading/habit", wrong.clone()).0, 422, "{wrong}");
    }
    assert_eq!(l.get("/api/reading/habit")["meta"], json!({ "unita": "pagine", "quanto": 10 }));
}

#[test]
fn what_was_written_in_the_other_unit_is_reckoned_at_the_pace_of_then_and_said_so() {
    let l = lib();
    let b = long(&l);
    aim(&l, "2026-03-01", json!({ "unita": "minuti", "quanto": 30 }));
    // pages without minutes: at forty pages an hour, as long as nobody's pace is known
    pages(&l, b, "2026-03-01", 20);
    assert_eq!(habit(&l, "2026-03-01")["oggi"], json!({ "giorno": "2026-03-01", "pagine": 20, "minuti": 0, "fatto": 30, "circa": true, "manca": 0, "conta": true }));
    // an hour measured: a page a minute
    sit(&l, b, json!({ "giorno": "2026-03-02", "pagine": 60, "minuti": 60 }));
    let h = habit(&l, "2026-03-02");
    assert!(h["oggi"]["fatto"] == 60 && h["oggi"]["circa"] == false, "{h}");
    pages(&l, b, "2026-03-03", 20);
    let h = habit(&l, "2026-03-03");
    assert!(h["oggi"]["fatto"] == 20 && h["oggi"]["circa"] == true && h["oggi"]["manca"] == 10, "{h}");
    // a pace learnt later does not go back to judge a day again: the 1st is worth what it was worth
    assert!(h["giorni"][0] == json!({ "giorno": "2026-03-01", "fatto": 30, "circa": true, "conta": true }) && h["serie"] == run(2, "2026-03-01", "2026-03-02"), "{h}");
    // the other way round: minutes alone, as a book read on the screen leaves, under a goal of pages
    aim(&l, "2026-03-04", json!({ "unita": "pagine", "quanto": 30 }));
    sit(&l, b, json!({ "giorno": "2026-03-04", "minuti": 20 }));
    let h = habit(&l, "2026-03-04");
    assert_eq!(h["oggi"], json!({ "giorno": "2026-03-04", "pagine": 0, "minuti": 20, "fatto": 20, "circa": true, "manca": 10, "conta": false }));
    // the days of the other goal are shown in the unit of today, and counted as they were
    assert!(h["unita"] == "pagine" && h["giorni"][1] == json!({ "giorno": "2026-03-02", "fatto": 60, "circa": false, "conta": true }), "{h}");
    // without a goal the figures are in what most sittings say
    aim(&l, "2026-03-05", json!({ "quanto": 0 }));
    assert_eq!(habit(&l, "2026-03-05")["unita"], "pagine");
    for day in ["2026-03-02", "2026-03-03", "2026-03-04"] { sit(&l, b, json!({ "giorno": day, "minuti": 5 })); }
    assert_eq!(habit(&l, "2026-03-05")["unita"], "minuti");
}

#[test]
fn the_last_twenty_six_weeks_and_what_each_day_of_the_week_is_worth() {
    let l = lib();
    let b = long(&l);
    // the 11th of March 2026 is a Wednesday
    for (day, n) in [("2026-03-02", 10), ("2026-03-04", 30), ("2026-03-09", 20), ("2026-03-11", 5)] { pages(&l, b, day, n); }
    let h = habit(&l, "2026-03-11");
    // twenty-six weeks that begin on a Monday, the last one as far as today
    assert_eq!((&h["dal"], &h["al"], &h["medie_dal"]), (&json!("2025-09-15"), &json!("2026-03-11"), &json!("2026-03-02")));
    assert_eq!(h["giorni"], json!([{ "giorno": "2026-03-02", "fatto": 10, "circa": false, "conta": true }, { "giorno": "2026-03-04", "fatto": 30, "circa": false, "conta": true },
        { "giorno": "2026-03-09", "fatto": 20, "circa": false, "conta": true }, { "giorno": "2026-03-11", "fatto": 5, "circa": false, "conta": true }]));
    // the averages are over the days there have been since the first sitting, read or not
    let w = h["feriali"].as_array().unwrap();
    assert_eq!(w.len(), 7);
    assert_eq!(w[0], json!({ "n": 1, "totale": 30, "letti": 2, "su": 2, "media": 15.0 }));
    assert_eq!(w[1], json!({ "n": 2, "totale": 0, "letti": 0, "su": 2, "media": 0.0 }));
    assert_eq!(w[2], json!({ "n": 3, "totale": 35, "letti": 2, "su": 2, "media": 17.5 }));
    assert_eq!(w[3], json!({ "n": 4, "totale": 0, "letti": 0, "su": 1, "media": 0.0 }));
    // each of them is the sittings one finds by asking for them
    let s = l.get("/api/sessions?dal=2026-03-02&al=2026-03-11&feriale=3");
    assert_eq!((&s["pagine"], &s["total"], &s["giorni"]), (&json!(35), &json!(2), &json!(2)), "{s}");
    // what is older than the weeks shown is in the runs, not in the calendar or in the averages
    pages(&l, b, "2025-09-01", 99); pages(&l, b, "2025-09-15", 7);
    let h = habit(&l, "2026-03-11");
    assert!(h["medie_dal"] == "2025-09-15" && h["giorni"][0]["giorno"] == "2025-09-15" && h["giorni"].as_array().unwrap().len() == 5, "{h}");
    assert_eq!(h["feriali"][0], json!({ "n": 1, "totale": 37, "letti": 3, "su": 26, "media": 1.4 }));
    assert_eq!(h["feriali"][3]["su"], 25);
    // on a Sunday the week is whole, on a Monday it has one day
    assert_eq!((&habit(&l, "2026-03-15")["dal"], &habit(&l, "2026-03-16")["dal"]), (&json!("2025-09-15"), &json!("2025-09-22")));
}

#[test]
fn each_one_of_the_house_has_a_habit_of_their_own() {
    let l = lib();
    let b = long(&l);
    sit(&l, b, json!({ "pagine": 10 }));
    l.put("/api/reading/habit", json!({ "unita": "pagine", "quanto": 30, "promemoria": "21:30" }));
    let anna = person(&l, "Anna");
    sits(&l, Some(anna));
    let h = l.get("/api/reading/habit");
    assert!(h["meta"].is_null() && h["promemoria"].is_null() && h["letto"] == false && h["oggi"]["fatto"] == 0 && h["serie"]["giorni"] == 0 && h["giorni"] == json!([]), "{h}");
    // the reminder is for who keeps the library on this computer: the others are not asked for an hour
    assert_eq!(h["ricorda"], false);
    assert_eq!(l.get("/api/sessions")["total"], 0);
    sit(&l, b, json!({ "minuti": 15 }));
    let h = l.put("/api/reading/habit", json!({ "unita": "minuti", "quanto": 10 }));
    assert!(h["meta"] == json!({ "unita": "minuti", "quanto": 10 }) && h["oggi"]["fatto"] == 15 && h["oggi"]["pagine"] == 0 && h["serie"]["giorni"] == 1, "{h}");
    sits(&l, None);
    let h = l.get("/api/reading/habit");
    assert!(h["meta"] == json!({ "unita": "pagine", "quanto": 30 }) && h["promemoria"] == "21:30" && h["ricorda"] == true && h["oggi"]["pagine"] == 10 && h["oggi"]["minuti"] == 0 && h["oggi"]["manca"] == 20, "{h}");
    assert_eq!(l.get("/api/sessions")["total"], 1);
    // what is in the bin is not counted, as in the other figures of reading
    l.del(&format!("/api/books/{b}"));
    let h = l.get("/api/reading/habit");
    assert!(h["letto"] == false && h["oggi"]["fatto"] == 0 && l.get("/api/sessions")["total"] == 0, "{h}");
    // who goes away takes their goal with them
    l.del(&format!("/api/readers/{anna}"));
    assert_eq!(l.0.db().query_row("SELECT count(*) FROM impostazioni WHERE chiave LIKE 'abitudine%'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn the_sittings_of_a_day_of_a_period_and_of_an_item() {
    let l = lib();
    let (a, b) = (long(&l), l.book(json!({ "titolo": "Ascoltato", "tipo_media": "audiolibro" })));
    let first = sit(&l, a, json!({ "giorno": "2026-03-02", "pagine": 10, "minuti": 20, "nota": "in treno" }));
    sit(&l, b, json!({ "giorno": "2026-03-02", "minuti": 30 }));
    sit(&l, a, json!({ "giorno": "2026-03-04", "pagine": 5 }));
    sit(&l, a, json!({ "giorno": "2026-02-20", "pagine": 7 }));
    let s = l.get("/api/sessions");
    assert_eq!((&s["total"], &s["pagine"], &s["minuti"], &s["giorni"]), (&json!(4), &json!(22), &json!(50), &json!(3)), "{s}");
    // the newest first, each with the item it is of
    let got: Vec<_> = s["items"].as_array().unwrap().iter().map(|x| (x["giorno"].as_str().unwrap(), x["titolo"].as_str().unwrap(), x["pagine"].as_i64(), x["minuti"].as_i64())).collect();
    assert_eq!(got, [("2026-03-04", "Lungo", Some(5), None), ("2026-03-02", "Ascoltato", None, Some(30)), ("2026-03-02", "Lungo", Some(10), Some(20)), ("2026-02-20", "Lungo", Some(7), None)]);
    assert!(s["items"][2]["id"] == first && s["items"][2]["nota"] == "in treno" && s["items"][1]["tipo_media"] == "audiolibro" && s["items"][2]["libro_id"] == a, "{s}");
    let n = |q: &str| l.get(&format!("/api/sessions?{q}"))["total"].as_i64().unwrap();
    assert_eq!((n("giorno=2026-03-02"), n("dal=2026-03-01"), n("al=2026-03-01"), n("dal=2026-03-02&al=2026-03-02"), n(&format!("libro={b}")), n("feriale=1"), n("feriale=5&dal=2026-03-01")), (2, 3, 1, 2, 1, 2, 0));
    // page after page, with the sums of all of them
    let s = l.get("/api/sessions?per=3&page=2");
    assert!(s["items"].as_array().unwrap().len() == 1 && s["items"][0]["giorno"] == "2026-02-20" && s["total"] == 4 && s["pagine"] == 22, "{s}");
    for wrong in ["dal=2026-02-31", "giorno=ieri", "feriale=8", "feriale=lun", "libro=x"] { assert_eq!(l.no("GET", &format!("/api/sessions?{wrong}"), Value::Null).0, 422, "{wrong}"); }
}

#[test]
fn the_reminder_comes_at_its_hour_and_only_while_the_goal_of_today_is_not_reached() {
    let l = lib();
    let b = long(&l);
    let due = |when: &str| reading::reminder(&l.0.db(), at(when)).unwrap();
    let said = |day: &str, words: &str| Some((format!("lettura:{day}"), words.to_string()));
    assert_eq!(due("2026-03-10 22:00"), None);
    // an hour without a goal has nothing to say
    aim(&l, "2026-03-01", json!({ "promemoria": "21:30" }));
    pages(&l, b, "2026-03-09", 3);
    assert_eq!(due("2026-03-10 22:00"), None);
    aim(&l, "2026-03-01", json!({ "unita": "pagine", "quanto": 30 }));
    assert_eq!(due("2026-03-10 21:29"), None);
    assert_eq!(due("2026-03-10 21:30"), said("2026-03-10", "Oggi mancano 30 pagine"));
    pages(&l, b, "2026-03-10", 24);
    assert_eq!(due("2026-03-10 23:59"), said("2026-03-10", "Oggi mancano 6 pagine"));
    pages(&l, b, "2026-03-10", 5);
    assert_eq!(due("2026-03-10 23:59"), said("2026-03-10", "Oggi manca 1 pagina"));
    pages(&l, b, "2026-03-10", 1);
    assert_eq!(due("2026-03-10 23:59"), None);
    // past midnight it is another day: its hour has not come, and when it comes it is another reminder
    assert_eq!(due("2026-03-11 00:00"), None);
    assert_eq!(due("2026-03-11 21:30"), said("2026-03-11", "Oggi mancano 30 pagine"));
    aim(&l, "2026-03-12", json!({ "unita": "minuti", "quanto": 20 }));
    assert_eq!(due("2026-03-12 22:00"), said("2026-03-12", "Oggi mancano 20 minuti"));
    sit(&l, b, json!({ "giorno": "2026-03-12", "minuti": 19 }));
    assert_eq!(due("2026-03-12 22:00"), said("2026-03-12", "Oggi manca 1 minuto"));
    // in the language of the library, with the cases it has
    l.put("/api/settings", json!({ "lingua": "en" }));
    assert_eq!(due("2026-03-12 22:00"), said("2026-03-12", "1 minute left today"));
    assert_eq!(due("2026-03-13 22:00"), said("2026-03-13", "20 minutes left today"));
    l.put("/api/settings", json!({ "lingua": "ar" }));
    let many = due("2026-03-13 22:00").unwrap().1;
    sit(&l, b, json!({ "giorno": "2026-03-13", "minuti": 18 }));
    let two = due("2026-03-13 22:00").unwrap().1;
    assert!(many != two && many.contains("20") && !many.contains("Oggi") && !two.contains("Oggi") && !many.contains('{') && !two.contains('{'), "{many} / {two}");
    l.put("/api/settings", json!({ "lingua": "it" }));
    // the goal put away takes the reminder with it
    aim(&l, "2026-03-14", json!({ "quanto": 0 }));
    assert_eq!(due("2026-03-14 22:00"), None);
    // it is for who keeps the library: the others of the house read on devices of their own
    let anna = person(&l, "Anna");
    let _anna = readers::As::new(readers::Who { id: anna, limited: false, away: false });
    aim(&l, "2026-03-14", json!({ "unita": "pagine", "quanto": 30, "promemoria": "08:00" }));
    assert_eq!(habit(&l, "2026-03-14")["oggi"]["manca"], 30);
    assert_eq!(due("2026-03-14 22:00"), None);
}

#[test]
fn years_of_sittings_answer_at_once() {
    let l = lib();
    let b = long(&l);
    aim(&l, "2016-01-01", json!({ "unita": "pagine", "quanto": 20 }));
    {
        // six a day for ten years, some with pages, some with minutes, some with both
        let c = l.0.db();
        c.execute_batch(&format!("WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 21899) INSERT INTO main.sedute (libro_id, giorno, pagine, minuti) \
            SELECT {b}, date('2016-03-14', '+' || (i / 6) || ' days'), CASE WHEN i % 3 < 2 THEN 5 + i % 7 END, CASE WHEN i % 3 > 0 THEN 10 + i % 11 END FROM n")).unwrap();
    }
    let mut slow = vec![];
    let mut time = |what: &str, f: &mut dyn FnMut()| { let t = Instant::now(); f(); let ms = t.elapsed().as_millis(); println!("{what:24} {ms:6} ms"); if ms > 3_000 { slow.push(format!("{what}: {ms} ms")); } };
    time("the habit", &mut || { let h = habit(&l, "2026-03-11"); assert!(h["record"]["giorni"] == 3650 && h["serie"]["giorni"] == 3650 && h["giorni"].as_array().unwrap().len() == 178, "{}", h["record"]); });
    time("the reminder", &mut || { reading::reminder(&l.0.db(), at("2026-03-11 22:00")).unwrap(); });
    time("the sittings of a weekday", &mut || { assert_eq!(l.get("/api/sessions?dal=2025-09-15&al=2026-03-11&feriale=3")["total"], 26 * 6); });
    time("all the sittings", &mut || { assert_eq!(l.get("/api/sessions")["total"], 21_900); });
    assert!(slow.is_empty(), "{slow:#?}");
}
