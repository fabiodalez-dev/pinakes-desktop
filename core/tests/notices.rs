//! What there is to say, on the days around each edge. The clock is given to every call: nothing here waits.
mod common;
use chrono::NaiveDateTime;
use common::*;
use pinakes_core::notices;
use serde_json::{json, Value};

fn at(day: &str, time: &str) -> NaiveDateTime { NaiveDateTime::parse_from_str(&format!("{day} {time}"), "%Y-%m-%d %H:%M").unwrap() }
fn noon(day: &str) -> NaiveDateTime { at(day, "12:00") }
/// The notices of a kind on a day, as (key, text).
fn said(l: &Lib, kind: &str, day: &str) -> Vec<(String, String)> {
    notices::list(&l.0.db(), noon(day)).unwrap()["items"].as_array().unwrap().iter().filter(|v| v["tipo"] == kind).map(|v| (v["chiave"].as_str().unwrap().into(), v["testo"].as_str().unwrap().into())).collect()
}
fn keys(v: &Value) -> Vec<String> { v["avvisi"].as_array().unwrap().iter().map(|x| x["chiave"].as_str().unwrap().to_string()).collect() }
fn due(l: &Lib, day: &str, time: &str) -> Value { notices::due(&l.0.db(), at(day, time)).unwrap() }
fn sent(l: &Lib, day: &str, k: &[String]) { notices::sent(&l.0.db(), noon(day), &json!({ "chiavi": k })).unwrap(); }
fn loan(l: &Lib, title: &str, who: &str, until: &str) -> i64 {
    let b = l.book(json!({ "titolo": title }));
    l.post("/api/loans", json!({ "libro_id": b, "persona": who, "data_prestito": "2031-03-01", "data_scadenza": until }))["id"].as_i64().unwrap()
}
fn on(l: &Lib) { l.put("/api/settings", json!({ "avvisi": "1" })); }

#[test]
fn a_loan_is_said_some_days_before_it_is_expected() {
    let l = lib();
    let id = loan(&l, "Il nome della rosa", "Marta", "2031-03-10");
    let key = format!("scadenza:{id}:2031-03-10");
    assert!(said(&l, "scadenza", "2031-03-07").is_empty(), "three days before is too early");
    assert_eq!(said(&l, "scadenza", "2031-03-08"), [(key.clone(), "In prestito a Marta: scade il 10/03/2031.".to_string())]);
    assert_eq!(said(&l, "scadenza", "2031-03-09"), [(key.clone(), "In prestito a Marta: scade domani.".to_string())]);
    assert_eq!(said(&l, "scadenza", "2031-03-10"), [(key.clone(), "In prestito a Marta: scade oggi.".to_string())]);
    assert!(said(&l, "scadenza", "2031-03-11").is_empty() && said(&l, "scaduto", "2031-03-10").is_empty(), "the day itself is not late");
    let v = notices::list(&l.0.db(), noon("2031-03-09")).unwrap();
    assert!(v["items"][0]["titolo"] == "Il nome della rosa" && v["items"][0]["pagina"] == format!("/prestiti/{id}") && v["items"][0]["prestito"] == id && v["items"][0]["urgente"] == false, "{v}");
    assert!(v["da_vedere"] == 1 && v["tipi"][0] == json!({ "id": "scadenza", "nome": "Prestiti in scadenza", "acceso": true, "n": 1 }), "{v}");
    // the days before are a choice
    l.put("/api/settings", json!({ "avvisi_anticipo": "5" }));
    assert!(said(&l, "scadenza", "2031-03-04").is_empty() && said(&l, "scadenza", "2031-03-05").len() == 1);
    l.put("/api/settings", json!({ "avvisi_anticipo": "0" }));
    assert!(said(&l, "scadenza", "2031-03-09").is_empty() && said(&l, "scadenza", "2031-03-10").len() == 1);
    // given more time, it is another day's notice; come back, none
    l.put("/api/settings", json!({ "avvisi_anticipo": "" }));
    l.post("/api/loans/renew", json!({ "ids": [id], "scadenza": "2031-03-20" }));
    assert!(said(&l, "scadenza", "2031-03-10").is_empty());
    assert_eq!(said(&l, "scadenza", "2031-03-19")[0].0, format!("scadenza:{id}:2031-03-20"));
    l.post(&format!("/api/loans/{id}/return"), json!({ "data": "2031-03-19" }));
    assert!(said(&l, "scadenza", "2031-03-19").is_empty());
}

#[test]
fn a_late_loan_is_said_the_day_after_and_then_once_a_week() {
    let l = lib();
    let id = loan(&l, "Kind of Blue", "Bruno", "2031-03-10");
    let first = (format!("scaduto:{id}:2031-03-11"), "In prestito a Bruno: scaduto il 10/03/2031.".to_string());
    assert_eq!(said(&l, "scaduto", "2031-03-11"), std::slice::from_ref(&first));
    for day in ["2031-03-12", "2031-03-14", "2031-03-17"] { assert_eq!(said(&l, "scaduto", day), std::slice::from_ref(&first), "{day}: the same notice all week"); }
    for (day, key) in [("2031-03-18", "2031-03-18"), ("2031-03-24", "2031-03-18"), ("2031-03-25", "2031-03-25"), ("2031-06-01", "2031-05-27")] {
        assert_eq!(said(&l, "scaduto", day)[0].0, format!("scaduto:{id}:{key}"), "{day}");
    }
    // told once, it is not told again until the week has gone by
    on(&l);
    let now = due(&l, "2031-03-11", "10:00");
    assert_eq!(keys(&now), std::slice::from_ref(&first.0));
    sent(&l, "2031-03-11", &keys(&now));
    for day in ["2031-03-11", "2031-03-12", "2031-03-17"] { assert!(keys(&due(&l, day, "10:00")).is_empty(), "{day}"); }
    assert_eq!(keys(&due(&l, "2031-03-18", "10:00")), [format!("scaduto:{id}:2031-03-18")]);
    l.post(&format!("/api/loans/{id}/return"), json!({ "data": "2031-03-18" }));
    assert!(said(&l, "scaduto", "2031-03-18").is_empty());
}

#[test]
fn what_belongs_to_others_has_to_go_back() {
    let l = lib();
    let id = l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Bruno", "dal": "2031-03-01", "entro": "2031-03-10" }))["id"].as_i64().unwrap();
    l.post("/api/borrowed", json!({ "titolo": "Senza giorno", "persona": "Carla", "dal": "2031-03-01" }));
    assert!(said(&l, "rendere", "2031-03-07").is_empty());
    assert_eq!(said(&l, "rendere", "2031-03-08"), [(format!("rendere:{id}:2031-03-10"), "Di Bruno: da restituire entro il 10/03/2031.".to_string())]);
    assert_eq!(said(&l, "rendere", "2031-03-09")[0].1, "Di Bruno: da restituire domani.");
    assert_eq!(said(&l, "rendere", "2031-03-10")[0].1, "Di Bruno: da restituire oggi.");
    assert_eq!(said(&l, "rendere", "2031-03-11"), [(format!("rendere:{id}:2031-03-11"), "Di Bruno: la restituzione era prevista il 10/03/2031.".to_string())]);
    assert_eq!(said(&l, "rendere", "2031-03-17")[0].0, format!("rendere:{id}:2031-03-11"));
    assert_eq!(said(&l, "rendere", "2031-03-18")[0].0, format!("rendere:{id}:2031-03-18"));
    assert_eq!(notices::list(&l.0.db(), noon("2031-03-18")).unwrap()["items"][0]["pagina"], "/prestiti/presi");
    l.put(&format!("/api/borrowed/{id}"), json!({ "titolo": "Suo", "persona": "Bruno", "dal": "2031-03-01", "entro": "2031-03-10", "reso": "2031-03-18" }));
    assert!(said(&l, "rendere", "2031-03-18").is_empty());
}

#[test]
fn whose_turn_has_come_is_said_when_the_item_is_at_home() {
    let l = lib();
    let id = loan(&l, "Terzo volume", "Marta", "2031-03-10");
    let book = l.get(&format!("/api/loans/{id}"))["libro_id"].as_i64().unwrap();
    let wait = l.post("/api/bookings", json!({ "libro_id": book, "persona": "Bruno" }))["id"].as_i64().unwrap();
    assert!(said(&l, "prenotazione", "2031-03-05").is_empty(), "it is out");
    l.post(&format!("/api/loans/{id}/return"), json!({ "data": "2031-03-06" }));
    assert_eq!(said(&l, "prenotazione", "2031-03-06"), [(format!("prenotazione:{wait}:2031-03-06"), "Bruno aspetta questo titolo: ora è in casa.".to_string())]);
    assert_eq!(said(&l, "prenotazione", "2031-03-20")[0].0, format!("prenotazione:{wait}:2031-03-06"), "one notice for as long as it waits");
    let v = notices::list(&l.0.db(), noon("2031-03-06")).unwrap();
    let n = v["items"].as_array().unwrap().iter().find(|x| x["tipo"] == "prenotazione").unwrap();
    assert!(n["urgente"] == true && n["pagina"] == "/prestiti/attese" && n["libro"] == book && n["persona"] == "Bruno", "{n}");
    // it does not wait for the hour of the notices, the others do
    on(&l);
    let other = loan(&l, "Altro", "Carla", "2031-03-07");
    assert_eq!(keys(&due(&l, "2031-03-06", "08:59")), [format!("prenotazione:{wait}:2031-03-06")]);
    assert_eq!(keys(&due(&l, "2031-03-06", "09:00")), [format!("scadenza:{other}:2031-03-07"), format!("prenotazione:{wait}:2031-03-06")]);
    l.put("/api/settings", json!({ "avvisi_ora": "18:30" }));
    assert_eq!(keys(&due(&l, "2031-03-06", "18:29")).len(), 1);
    assert_eq!(keys(&due(&l, "2031-03-06", "18:30")).len(), 2);
}

#[test]
fn a_subscription_about_to_end_and_one_that_ended() {
    let l = lib();
    let m = l.post("/api/periodicals", json!({ "titolo": "La Lanterna", "periodicita": "mensile" }))["id"].as_i64().unwrap();
    let sub = |b: Value| l.post("/api/periodicals/subscriptions", b)["id"].as_i64().unwrap();
    let id = sub(json!({ "testata_id": m, "fornitore": "L’edicola", "scadenza": "2031-03-10" }));
    sub(json!({ "testata_id": m, "fornitore": "Da sé", "scadenza": "2031-03-10", "automatico": 1 }));
    sub(json!({ "testata_id": m, "fornitore": "Finito", "scadenza": "2031-03-10", "attivo": 0 }));
    sub(json!({ "testata_id": m, "fornitore": "Senza fine" }));
    assert!(said(&l, "abbonamento", "2031-03-07").is_empty());
    assert_eq!(said(&l, "abbonamento", "2031-03-08"), [(format!("abbonamento:{id}:2031-03-10"), "Abbonamento con L’edicola: scade il 10/03/2031.".to_string())]);
    assert_eq!(said(&l, "abbonamento", "2031-03-09")[0].1, "Abbonamento con L’edicola: scade domani.");
    assert_eq!(said(&l, "abbonamento", "2031-03-10")[0].1, "Abbonamento con L’edicola: scade oggi.");
    // ended: said once more, and never again after that
    let ended = (format!("abbonamento:{id}:2031-03-11"), "Abbonamento con L’edicola: scaduto il 10/03/2031.".to_string());
    for day in ["2031-03-11", "2031-03-25", "2032-03-11"] { assert_eq!(said(&l, "abbonamento", day), std::slice::from_ref(&ended), "{day}"); }
    let v = notices::list(&l.0.db(), noon("2031-03-11")).unwrap();
    assert!(v["items"][0]["titolo"] == "La Lanterna" && v["items"][0]["pagina"] == "/emeroteca/abbonamenti" && v["items"][0]["abbonamento"] == id && v["items"][0]["testata"] == m, "{v}");
}

#[test]
fn an_issue_that_was_expected_and_did_not_arrive() {
    let l = lib();
    let m = l.post("/api/periodicals", json!({ "titolo": "La Lanterna", "periodicita": "mensile" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/periodicals/{m}/generate"), json!({ "anno": 2031 }));
    let n: Vec<i64> = l.get(&format!("/api/periodicals/issues?testata={m}&per=100"))["items"].as_array().unwrap().iter().map(|f| f["id"].as_i64().unwrap()).collect();
    let days: Vec<String> = l.get(&format!("/api/periodicals/issues?testata={m}&per=100"))["items"].as_array().unwrap().iter().filter_map(|f| f["data_pubblicazione"].as_str().map(String::from)).collect();
    assert_eq!(n.len(), 12);
    let (first, second) = (days.iter().min().unwrap().clone(), { let mut d = days.clone(); d.sort(); d[1].clone() });
    // an issue still to come is not missing: on its day it is expected, the day after it is late
    assert!(said(&l, "fascicolo", &first).is_empty());
    let next = (chrono::NaiveDate::parse_from_str(&first, "%Y-%m-%d").unwrap() + chrono::Duration::days(1)).to_string();
    assert_eq!(said(&l, "fascicolo", &next), [(format!("fascicolo:{m}:{first}"), "Un fascicolo atteso non è arrivato. Fascicoli che mancano: 1".to_string())]);
    // another one late is another notice, and the number is the one of the page it leads to
    let later = (chrono::NaiveDate::parse_from_str(&second, "%Y-%m-%d").unwrap() + chrono::Duration::days(1)).to_string();
    assert_eq!(said(&l, "fascicolo", &later), [(format!("fascicolo:{m}:{second}"), "Un fascicolo atteso non è arrivato. Fascicoli che mancano: 2".to_string())]);
    let v = notices::list(&l.0.db(), noon(&later)).unwrap();
    assert!(v["items"][0]["titolo"] == "La Lanterna" && v["items"][0]["pagina"] == format!("/emeroteca/mancano?testata={m}"), "{v}");
    // what is missing has one meaning: one marked so by hand counts, one that came does not; and with none late there is nothing to say
    let by = |d: &str| l.get(&format!("/api/periodicals/issues?testata={m}&per=100"))["items"].as_array().unwrap().iter().find(|f| f["data_pubblicazione"] == d).unwrap()["id"].as_i64().unwrap();
    l.put("/api/periodicals/issues/state", json!({ "ids": [by(&first)], "stato": "posseduto" }));
    l.put("/api/periodicals/issues/state", json!({ "ids": [n[11]], "stato": "mancante" }));
    assert_eq!(said(&l, "fascicolo", &later)[0].1, "Un fascicolo atteso non è arrivato. Fascicoli che mancano: 2");
    l.put("/api/periodicals/issues/state", json!({ "ids": [by(&second)], "stato": "posseduto" }));
    assert!(said(&l, "fascicolo", &later).is_empty(), "one marked missing by hand is known already");
    // the same number as the page, asked today: everything of 2020 is late now
    l.post(&format!("/api/periodicals/{m}/generate"), json!({ "anno": 2020 }));
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let page = l.get(&format!("/api/periodicals/issues?stato=mancano&testata={m}&per=300"))["items"].as_array().unwrap().len();
    assert_eq!(said(&l, "fascicolo", &today)[0].1, format!("Un fascicolo atteso non è arrivato. Fascicoli che mancano: {page}"));
}

#[test]
fn nothing_is_told_to_the_system_until_it_is_turned_on_and_nothing_twice() {
    let l = lib();
    let id = loan(&l, "Il nome della rosa", "Marta", "2031-03-10");
    let key = format!("scadenza:{id}:2031-03-10");
    let off = due(&l, "2031-03-09", "12:00");
    assert!(keys(&off).is_empty() && off["insieme"].is_null(), "off until somebody turns it on: {off}");
    assert_eq!(said(&l, "scadenza", "2031-03-09").len(), 1, "the list of the program does not depend on it");
    on(&l);
    let now = due(&l, "2031-03-09", "12:00");
    assert!(keys(&now) == [key.clone()] && now["insieme"].is_null() && now["apri"] == "Apri", "{now}");
    // asking does not mark: only what the system took is not asked again
    assert_eq!(keys(&due(&l, "2031-03-09", "12:05")), std::slice::from_ref(&key));
    sent(&l, "2031-03-09", &[key.clone(), "scadenza:999:2031-03-10".into(), "qualunque cosa".into()]);
    assert!(keys(&due(&l, "2031-03-09", "12:10")).is_empty() && keys(&due(&l, "2031-03-10", "12:00")).is_empty());
    let rows: i64 = l.0.db().query_row("SELECT count(*) FROM avvisi", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1, "only what is in the list is written");
    let v = notices::list(&l.0.db(), noon("2031-03-10")).unwrap();
    assert!(v["items"][0]["inviato"] == true && v["items"][0]["visto"] == false && v["da_vedere"] == 1, "told to the system is not seen by the person: {v}");
    l.put("/api/settings", json!({ "avvisi": "" }));
    loan(&l, "Altro", "Bruno", "2031-03-10");
    assert!(keys(&due(&l, "2031-03-10", "12:00")).is_empty());
}

#[test]
fn a_kind_turned_off_stays_in_the_list_and_is_not_told() {
    let l = lib();
    on(&l);
    let id = loan(&l, "Il nome della rosa", "Marta", "2031-03-10");
    let late = loan(&l, "Kind of Blue", "Bruno", "2031-03-05");
    assert_eq!(keys(&due(&l, "2031-03-09", "12:00")), [format!("scadenza:{id}:2031-03-10"), format!("scaduto:{late}:2031-03-06")]);
    l.put("/api/settings", json!({ "avvisi_tipi": "-scadenza,scaduto" }));
    assert_eq!(keys(&due(&l, "2031-03-09", "12:00")), [format!("scaduto:{late}:2031-03-06")]);
    let v = notices::list(&l.0.db(), noon("2031-03-09")).unwrap();
    assert!(v["da_vedere"] == 2 && v["tipi"][0]["acceso"] == false && v["tipi"][1]["acceso"] == true && v["tipi"][2]["acceso"] == true, "a kind nobody chose about is as it was born: {v}");
    l.put("/api/settings", json!({ "avvisi_tipi": "-scadenza,-scaduto,-rendere,-prenotazione,-abbonamento,-fascicolo" }));
    assert!(keys(&due(&l, "2031-03-09", "12:00")).is_empty());
}

#[test]
fn more_than_three_at_once_are_one_for_the_system() {
    let l = lib();
    on(&l);
    for t in ["Uno", "Due", "Tre"] { loan(&l, t, "Marta", "2031-03-10"); }
    let three = due(&l, "2031-03-09", "12:00");
    assert!(keys(&three).len() == 3 && three["insieme"].is_null(), "{three}");
    loan(&l, "Quattro", "Marta", "2031-03-10");
    loan(&l, "Cinque", "Marta", "2031-03-10");
    let five = due(&l, "2031-03-09", "12:00");
    assert_eq!(keys(&five).len(), 5);
    assert_eq!(five["insieme"], json!({ "titolo": "Avvisi: 5", "testo": "Uno · Due · Tre · …", "pagina": "/avvisi" }));
    // the one that was told stands for all of them
    sent(&l, "2031-03-09", &keys(&five));
    assert!(keys(&due(&l, "2031-03-09", "12:30")).is_empty());
}

#[test]
fn what_is_set_aside_is_not_counted_and_not_told() {
    let l = lib();
    on(&l);
    let a = loan(&l, "Uno", "Marta", "2031-03-10");
    loan(&l, "Due", "Marta", "2031-03-10");
    l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Bruno", "dal": "2031-03-01", "entro": "2031-03-10" }));
    let seen = |b: Value| notices::seen(&l.0.db(), noon("2031-03-09"), &b).unwrap();
    let v = seen(json!({ "chiavi": [format!("scadenza:{a}:2031-03-10"), "inventata"] }));
    assert!(v["da_vedere"] == 2 && v["items"][0]["visto"] == true && v["items"][1]["visto"] == false && v["tipi"][0]["n"] == 1, "{v}");
    assert_eq!(keys(&due(&l, "2031-03-09", "12:00")).len(), 2, "what was set aside in the program is not told by the system afterwards");
    // a whole kind, then everything
    let v = seen(json!({ "tutti": true, "tipo": "scadenza" }));
    assert!(v["da_vedere"] == 1 && v["tipi"][0]["n"] == 0 && v["tipi"][2]["n"] == 1, "{v}");
    assert_eq!(seen(json!({ "tutti": true }))["da_vedere"], 0);
    assert!(keys(&due(&l, "2031-03-09", "12:00")).is_empty());
    // the same thing on another day is another notice
    assert_eq!(notices::list(&l.0.db(), noon("2031-03-11")).unwrap()["da_vedere"], 3);
    assert_eq!(l.no("POST", "/api/notices/seen", json!({ "chiavi": ["x".repeat(81)] })).0, 422);
}

#[test]
fn what_is_no_longer_true_is_forgotten_after_a_while_and_what_is_true_never() {
    let l = lib();
    let m = l.post("/api/periodicals", json!({ "titolo": "La Lanterna" }))["id"].as_i64().unwrap();
    let id = l.post("/api/periodicals/subscriptions", json!({ "testata_id": m, "fornitore": "L’edicola", "scadenza": "2031-03-10" }))["id"].as_i64().unwrap();
    let still = format!("abbonamento:{id}:2031-03-11");
    for (k, when) in [(still.as_str(), "2031-03-11T10:00:00"), ("scaduto:7:2031-03-11", "2031-03-11T10:00:00"), ("scaduto:7:2031-06-20", "2031-06-20T10:00:00")] {
        l.0.db().execute("INSERT INTO avvisi (chiave, inviato_il, visto_il) VALUES (?, ?, ?)", [k, when, when]).unwrap();
    }
    notices::seen(&l.0.db(), noon("2031-07-01"), &json!({ "chiavi": [] })).unwrap();
    let left: Vec<String> = { let c = l.0.db(); let mut s = c.prepare("SELECT chiave FROM avvisi ORDER BY chiave").unwrap(); let v = s.query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap(); v };
    assert_eq!(left, [still.clone(), "scaduto:7:2031-06-20".to_string()], "the old one that is gone goes; the old one that is still true stays seen");
    assert_eq!(notices::list(&l.0.db(), noon("2031-07-01")).unwrap()["da_vedere"], 0);
}

#[test]
fn the_settings_take_only_what_makes_sense_and_the_switch_stays_on_this_computer() {
    let l = lib();
    for bad in [json!({ "avvisi": "si" }), json!({ "avvisi_tipi": "boh" }), json!({ "avvisi_tipi": "scadenza,-boh" }), json!({ "avvisi_anticipo": "31" }), json!({ "avvisi_anticipo": "-1" }), json!({ "avvisi_anticipo": "x" }),
        json!({ "avvisi_ora": "25:00" }), json!({ "avvisi_ora": "9:00" }), json!({ "avvisi_ora": "09:60" })] {
        let (s, v) = l.call("PUT", "/api/settings", bad.clone());
        assert!(s == 422 && v["data"]["field"] == *bad.as_object().unwrap().keys().next().unwrap(), "{bad}: {s} {v}");
    }
    let v = l.get("/api/settings");
    assert!(v["avvisi"].is_null() && v["avvisi_ora"].is_null(), "nothing is on, and nothing chosen, in a new library: {v}");
    let v = l.get("/api/notices");
    assert!(v["acceso"] == false && v["anticipo"] == 2 && v["ora"] == "09:00" && v["items"] == json!([]) && v["da_vedere"] == 0, "{v}");
    l.put("/api/settings", json!({ "avvisi": "1", "avvisi_tipi": "scadenza,-fascicolo", "avvisi_anticipo": "7", "avvisi_ora": "07:15" }));
    let v = l.get("/api/notices");
    assert!(v["acceso"] == true && v["anticipo"] == 7 && v["ora"] == "07:15" && v["tipi"][5]["acceso"] == false, "{v}");
    // a copy taken to another computer does not turn the notices on there; what was chosen about them goes with it
    l.book(json!({ "titolo": "Uno" }));
    let file: Value = serde_json::from_slice(&l.file("/api/export/json")).unwrap();
    let kept: Vec<&str> = file["tabelle"]["impostazioni"].as_array().unwrap().iter().filter_map(|r| r["chiave"].as_str()).filter(|k| k.starts_with("avvisi")).collect();
    assert_eq!(kept, ["avvisi_anticipo", "avvisi_ora", "avvisi_tipi"]);
    assert!(file["tabelle"]["avvisi"].is_null(), "what this computer said is not in the file");
}

#[test]
fn the_window_asks_without_a_copy_being_made_and_in_the_language_of_the_library() {
    let l = lib();
    on(&l);
    let id = loan(&l, "Il nome della rosa", "Marta", "2031-03-10");
    // a library opened again: the first change of the day makes a copy, asking what to tell does not
    let again = pinakes_core::App::with(&l.1, Box::new(pinakes_core::scrape::Recorded(fixtures()))).unwrap();
    let ask = |m: &str, p: &str, b: Value| match again.handle(pinakes_core::Req::new(m, p, b.to_string().into_bytes())) { pinakes_core::Reply::Json(s, v) => { assert_eq!(s, 200, "{p}: {v}"); v } _ => panic!() };
    let copies = || ask("GET", "/api/copies", json!({}))["items"].as_array().unwrap().len();
    let before = copies();
    let v = ask("POST", "/api/notices/due", json!({}));
    assert!(v["avvisi"].is_array() && v["apri"] == "Apri", "{v}");
    ask("POST", "/api/notices/sent", json!({ "chiavi": [] }));
    assert_eq!(copies(), before);
    ask("POST", "/api/notices/seen", json!({ "chiavi": [] }));
    assert_eq!(copies(), before + 1, "setting one aside is a change like any other");
    // the words are those of the interface
    l.put("/api/settings", json!({ "lingua": "en" }));
    let v = notices::list(&l.0.db(), noon("2031-03-09")).unwrap();
    assert!(v["items"][0]["chiave"] == format!("scadenza:{id}:2031-03-10") && !v["items"][0]["testo"].as_str().unwrap().contains("prestito") && v["items"][0]["testo"].as_str().unwrap().contains("Marta"), "{v}");
    assert_ne!(v["tipi"][0]["nome"], "Prestiti in scadenza");
}

/// The copies have their own clock (the one of the computer): here the days are moved in what they wrote.
#[test]
fn a_copy_that_failed_and_a_good_one_grown_old_are_said() {
    let l = lib();
    let now = chrono::Local::now().naive_local();
    let copy = |l: &Lib, days: i64| notices::list(&l.0.db(), now + chrono::Duration::days(days)).unwrap()["items"].as_array().unwrap().iter().filter(|v| v["tipo"] == "copia")
        .map(|v| (v["chiave"].as_str().unwrap().to_string(), v["testo"].as_str().unwrap().to_string(), v["pagina"].as_str().unwrap().to_string(), v["urgente"] == true)).collect::<Vec<_>>();
    assert_eq!(copy(&l, 0), vec![], "an empty library has no copy, and nothing to be told");
    l.book(json!({ "titolo": "Uno" }));
    pinakes_core::copies::make(&l.0, &l.0.db(), "giornaliera").unwrap();
    assert_eq!(copy(&l, 0), vec![], "a copy that reads back");
    // three weeks without a change: the newest good copy is of then
    {
        let c = l.0.db();
        let mut rec: Value = serde_json::from_str(&c.query_row("SELECT valore FROM impostazioni WHERE chiave = 'copie_verifica'", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
        for (_, v) in rec["esiti"].as_object_mut().unwrap() { v["fatta"] = json!((now - chrono::Duration::days(21)).format("%Y-%m-%dT%H:%M:%S").to_string()); }
        c.execute("UPDATE impostazioni SET valore = ? WHERE chiave = 'copie_verifica'", [rec.to_string()]).unwrap();
    }
    let old = copy(&l, 0);
    assert_eq!(old.iter().map(|x| (x.1.as_str(), x.2.as_str(), x.3)).collect::<Vec<_>>(), vec![("L’ultima copia verificata ha più di 14 giorni.", "/scambio", false)]);
    assert!(old[0].0.starts_with("copia:2:"), "{old:?}");
    // a copy that cannot be made is said at once, whatever the hour chosen, and takes the place of the other
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let (dir, aside) = (l.1.join("copie"), l.1.join("copie-da-parte"));
    std::fs::rename(&dir, &aside).unwrap();
    std::fs::write(&dir, b"").unwrap();
    assert!(pinakes_core::copies::make(&l.0, &l.0.db(), "importazione").is_err());
    std::fs::remove_file(&dir).unwrap();
    std::fs::rename(&aside, &dir).unwrap();
    let bad = copy(&l, 0);
    assert_eq!(bad.iter().map(|x| (x.1.as_str(), x.2.as_str(), x.3)).collect::<Vec<_>>(), vec![("L’ultima copia di sicurezza non è riuscita.", "/scambio", true)]);
    assert!(bad[0].0.starts_with("copia:1:"), "{bad:?}");
    // the same notice for a week, then a new one
    assert_eq!(copy(&l, 3)[0].0, bad[0].0);
    assert_ne!(copy(&l, 8)[0].0, bad[0].0);
    // and it is a kind like the others: named, and told to the system unless turned off
    let k = notices::list(&l.0.db(), now).unwrap()["tipi"].as_array().unwrap().iter().find(|k| k["id"] == "copia").cloned().unwrap();
    assert_eq!((k["nome"].as_str().unwrap(), &k["acceso"], &k["n"]), ("Copie di sicurezza", &json!(true), &json!(1)));
    // a good copy ends it
    assert_eq!(l.post("/api/copies/verify", json!({}))["salute"]["stato"], "ok");
    assert_eq!(copy(&l, 0), vec![]);
}

/// The goal of the day has an hour of its own: from then on, and until it is reached, it is a notice like the others, once a day.
#[test]
fn the_goal_of_the_day_is_reminded_at_its_own_hour() {
    let l = lib();
    on(&l);
    let b = l.book(json!({ "titolo": "Lungo", "numero_pagine": 900 }));
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    pinakes_core::reading::aim(&l.0.db(), &json!({ "unita": "pagine", "quanto": 30, "promemoria": "21:30" }), day("2031-03-01")).unwrap();
    let read = |d: &str, n: i64| { l.post(&format!("/api/books/{b}/sessions"), json!({ "giorno": d, "pagine": n })); };
    let told = |d: &str, t: &str| due(&l, d, t)["avvisi"].as_array().unwrap().iter().filter(|v| v["tipo"] == "lettura").map(|v| (v["chiave"].as_str().unwrap().to_string(), v["testo"].as_str().unwrap().to_string(), v["pagina"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    // the hour of the other notices is nine in the morning: this one waits for its own
    assert_eq!(told("2031-03-10", "21:29"), vec![]);
    assert_eq!(told("2031-03-10", "21:30"), vec![("lettura:0:2031-03-10".to_string(), "Oggi mancano 30 pagine".to_string(), "/".to_string())]);
    // what is left is said as it is now, under the same key: the system is told once
    read("2031-03-10", 24);
    assert_eq!(told("2031-03-10", "22:00"), vec![("lettura:0:2031-03-10".to_string(), "Oggi mancano 6 pagine".to_string(), "/".to_string())]);
    notices::sent(&l.0.db(), at("2031-03-10", "22:00"), &json!({ "chiavi": ["lettura:0:2031-03-10"] })).unwrap();
    assert_eq!(told("2031-03-10", "23:00"), vec![]);
    // reached: nothing is left to say, on the page either
    read("2031-03-10", 6);
    assert_eq!(said(&l, "lettura", "2031-03-10"), vec![]);
    // another day, another reminder
    assert_eq!(told("2031-03-11", "21:30").iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["lettura:0:2031-03-11"]);
    let k = notices::list(&l.0.db(), at("2031-03-11", "21:30")).unwrap()["tipi"].as_array().unwrap().iter().find(|k| k["id"] == "lettura").cloned().unwrap();
    assert_eq!((k["nome"].as_str().unwrap(), &k["acceso"]), ("Meta di lettura del giorno", &json!(true)));
}

#[test]
fn what_is_new_from_who_is_followed_is_said_from_the_day_it_was_found() {
    let l = lib();
    let b = l.book(json!({ "titolo": "It", "autori": [{ "nome": "Stephen King" }] }));
    let a = l.get(&format!("/api/books/{b}"))["autori"][0]["id"].clone();
    let f = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2031-01-01" }))["id"].as_i64().unwrap();
    // as the catalogues would have answered on that day: the clock of the notices is the one given
    let found = |title: &str, when: &str| -> i64 {
        let c = l.0.db();
        c.execute("INSERT INTO novita (osservato_id, opera, titolo, autori, data, fonte, trovata_il) VALUES (?1, lower(?2) || '|king stephen|libro', ?2, 'Stephen King', '2031', 'Open Library', ?3)", rusqlite::params![f, title, when]).unwrap();
        c.last_insert_rowid()
    };
    assert!(said(&l, "novita", "2031-03-10").is_empty(), "to follow somebody is not yet news");
    let first = found("Holly", "2031-03-10 10:00:00");
    // not before the day it was found, and the same notice ever after
    assert!(said(&l, "novita", "2031-03-09").is_empty());
    let one = (format!("novita:{f}:2031-03-10"), "Novità trovate: 1".to_string());
    for day in ["2031-03-10", "2031-03-11", "2031-06-01"] { assert_eq!(said(&l, "novita", day), std::slice::from_ref(&one), "{day}"); }
    let v = notices::list(&l.0.db(), noon("2031-03-10")).unwrap();
    assert!(v["items"][0]["titolo"] == "Stephen King" && v["items"][0]["pagina"] == "/novita" && v["items"][0]["seguito"] == f, "{v}");
    assert_eq!(v["tipi"][8], json!({ "id": "novita", "nome": "Novità di autori e collane seguiti", "acceso": true, "n": 1 }));
    // the system is told once
    on(&l);
    let k = keys(&due(&l, "2031-03-10", "12:00"));
    assert_eq!(k, std::slice::from_ref(&one.0));
    sent(&l, "2031-03-10", &k);
    assert!(keys(&due(&l, "2031-03-11", "12:00")).is_empty());
    // another title found later is another notice, which counts both
    found("Fairy Tale", "2031-03-15 10:00:00");
    assert_eq!(said(&l, "novita", "2031-03-14"), std::slice::from_ref(&one));
    let two = format!("novita:{f}:2031-03-15");
    assert_eq!(said(&l, "novita", "2031-03-15"), [(two.clone(), "Novità trovate: 2".to_string())]);
    assert_eq!(keys(&due(&l, "2031-03-15", "12:00")), std::slice::from_ref(&two));
    // a kind like the others: turned off, it stays in the list and the system is not told
    l.put("/api/settings", json!({ "avvisi_tipi": "-novita" }));
    assert!(keys(&due(&l, "2031-03-15", "12:00")).is_empty() && said(&l, "novita", "2031-03-15").len() == 1);
    l.put("/api/settings", json!({ "avvisi_tipi": "" }));
    // seen, or in the library: it is no longer counted, and with nothing left there is nothing to say
    l.put(&format!("/api/releases/{first}"), json!({ "stato": "vista" }));
    assert_eq!(said(&l, "novita", "2031-03-15"), [(two, "Novità trovate: 1".to_string())]);
    l.book(json!({ "titolo": "Fairy Tale", "autori": [{ "nome": "King, Stephen" }] }));
    assert!(said(&l, "novita", "2031-03-15").is_empty());
    // nor of somebody who is not followed any more
    found("Billy Summers", "2031-03-16 10:00:00");
    assert_eq!(said(&l, "novita", "2031-03-16").len(), 1);
    l.del(&format!("/api/releases/follow/{f}"));
    assert!(said(&l, "novita", "2031-03-16").is_empty());
}

#[test]
fn an_order_is_said_the_day_it_is_expected_and_then_while_it_is_late() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1 }));
    let plain = l.book(json!({ "titolo": "Solo un desiderio", "is_desiderata": 1 }));
    let order = |id: i64, b: Value| l.put(&format!("/api/books/{id}/order"), b);
    order(w, json!({ "acquisto": "ordinato", "from_where": "Libreria Centrale", "ordinato_il": "2031-03-01", "atteso_il": "2031-03-10" }));
    assert!(said(&l, "arrivo", "2031-03-09").is_empty() && said(&l, "ritardo", "2031-03-10").is_empty(), "nothing the day before, and the day itself is not late");
    assert_eq!(said(&l, "arrivo", "2031-03-10"), [(format!("arrivo:{w}:2031-03-10"), "Ordinato da Libreria Centrale: è atteso oggi.".to_string())]);
    assert!(said(&l, "arrivo", "2031-03-11").is_empty());
    let first = (format!("ritardo:{w}:2031-03-11"), "Atteso il 10/03/2031: non è ancora arrivato.".to_string());
    assert_eq!(said(&l, "ritardo", "2031-03-11"), std::slice::from_ref(&first));
    assert_eq!(said(&l, "ritardo", "2031-03-17"), std::slice::from_ref(&first), "the same notice all week");
    assert_eq!(said(&l, "ritardo", "2031-03-18")[0].0, format!("ritardo:{w}:2031-03-18"));
    let v = notices::list(&l.0.db(), noon("2031-03-11")).unwrap();
    assert!(v["items"][0]["titolo"] == "Baudolino" && v["items"][0]["pagina"] == format!("/libro/{w}") && v["items"][0]["libro"] == w, "{v}");
    assert!(v["tipi"].as_array().unwrap().contains(&json!({ "id": "ritardo", "nome": "Ordini in ritardo", "acceso": true, "n": 1 })), "{v}");
    assert!(v["tipi"].as_array().unwrap().iter().any(|k| k["id"] == "arrivo" && k["nome"] == "Ordini attesi oggi"), "{v}");
    // the shop says it is on its way: until it is here it is late all the same
    order(w, json!({ "acquisto": "in_arrivo" }));
    assert_eq!(said(&l, "ritardo", "2031-03-11"), std::slice::from_ref(&first));
    // another day is expected: it is another day's notice
    order(w, json!({ "atteso_il": "2031-03-20" }));
    assert!(said(&l, "ritardo", "2031-03-18").is_empty());
    assert_eq!(said(&l, "arrivo", "2031-03-20")[0].0, format!("arrivo:{w}:2031-03-20"));
    // one that names no shop
    order(plain, json!({ "acquisto": "ordinato", "ordinato_il": "2031-03-01", "atteso_il": "2031-03-20" }));
    assert!(said(&l, "arrivo", "2031-03-20").contains(&(format!("arrivo:{plain}:2031-03-20"), "È atteso oggi.".to_string())));
    // arrived, or no longer ordered: there is nothing more to say, even if the day stays written
    l.put(&format!("/api/books/{w}"), json!({ "is_desiderata": 0, "data_acquisizione": "2031-03-19" }));
    order(plain, json!({ "acquisto": "" }));
    assert!(said(&l, "arrivo", "2031-03-20").is_empty() && said(&l, "ritardo", "2031-03-25").is_empty());
    // and what goes in the bin while it is on its way
    order(plain, json!({ "acquisto": "ordinato" }));
    assert_eq!(said(&l, "ritardo", "2031-03-25").len(), 1);
    l.del(&format!("/api/books/{plain}"));
    assert!(said(&l, "ritardo", "2031-03-25").is_empty());
}
