//! The people of the house: one library, and for each what they read, think and want.
mod common;
use common::*;
use serde_json::{json, Value};

fn person(l: &Lib, b: Value) -> i64 { l.post("/api/readers", b)["id"].as_i64().unwrap() }
fn sits(l: &Lib, who: Option<i64>) { l.put("/api/readers/now", json!({ "id": who })); }

#[test]
fn each_one_has_their_own_diary_on_the_same_shelves() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Dune", "numero_pagine": 500, "stato_lettura": "letto", "date_started": "2024-01-01", "date_read": "2024-02-01", "rating": 5, "private_comment": "Mio" }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Nota mia" }));
    l.post(&format!("/api/books/{a}/sessions"), json!({ "pagine": 10 }));
    l.put("/api/goal/2024", json!({ "n": 12 }));
    let anna = person(&l, json!({ "nome": "Anna" }));
    // whoever keeps the library sees no difference
    let mine = l.get(&format!("/api/books/{a}"));
    assert!(mine["rating"] == 5 && mine["private_comment"] == "Mio", "{mine}");
    sits(&l, Some(anna));
    let b = l.get(&format!("/api/books/{a}"));
    assert!(b["stato_lettura"] == "da_leggere" && b["rating"].is_null() && b["private_comment"].is_null() && b["titolo"] == "Dune", "{b}");
    let d = l.get(&format!("/api/books/{a}/diary"));
    assert!(d["letture"] == json!([]) && d["appunti"] == json!([]) && d["sedute"] == json!([]), "{d}");
    assert!(l.get("/api/stats?anno=2024")["obiettivo"].is_null() && l.get("/api/stats?anno=2024")["totali"]["letti"] == 0);
    assert_eq!(l.titles("/api/books?stato=letto").len(), 0);
    // what they write is theirs
    l.put(&format!("/api/books/{a}"), json!({ "stato_lettura": "in_lettura", "date_started": "2025-03-01", "pagina_corrente": 40, "rating": 2.5, "titolo": "Dune, Frank Herbert" }));
    l.put(&format!("/api/books/{a}"), json!({ "stato_lettura": "letto", "date_read": "2025-04-01" }));
    let note = l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Nota di Anna" }))["id"].clone();
    l.post(&format!("/api/books/{a}/sessions"), json!({ "pagine": 30, "minuti": 60 }));
    l.put("/api/goal/2024", json!({ "n": 3 }));
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": a }));
    let d = l.get(&format!("/api/books/{a}/diary"));
    assert!(d["letture"].as_array().unwrap().len() == 1 && d["letture"][0]["fine"] == "2025-04-01" && d["appunti"][0]["testo"] == "Nota di Anna" && d["sedute"].as_array().unwrap().len() == 1, "{d}");
    assert!(l.get("/api/stats?anno=2025")["diario"].as_array().unwrap().len() == 1 && l.get("/api/stats?anno=2024")["diario"] == json!([]));
    sits(&l, None);
    let b = l.get(&format!("/api/books/{a}"));
    assert!(b["rating"] == 5 && b["date_read"] == "2024-02-01" && b["pagina_corrente"].is_null() && b["titolo"] == "Dune, Frank Herbert", "the item is one, the reading is not: {b}");
    let d = l.get(&format!("/api/books/{a}/diary"));
    assert!(d["letture"].as_array().unwrap().len() == 1 && d["appunti"].as_array().unwrap().len() == 1 && d["appunti"][0]["testo"] == "Nota mia", "{d}");
    assert!(l.get("/api/stats?anno=2024")["obiettivo"] == 12 && l.get("/api/timer")["cronometro"].is_null());
    // nor can the notes of another be changed by their number
    assert_eq!(l.no("PUT", &format!("/api/notes/{note}"), json!({ "testo": "x" })).0, 404);
    assert_eq!(l.no("DELETE", &format!("/api/notes/{note}"), Value::Null).0, 404);
    // who goes takes what was theirs, and nothing else
    l.del(&format!("/api/readers/{anna}"));
    assert_eq!(l.get("/api/readers"), json!({ "items": [], "ora": null }));
    let left: i64 = l.0.db().query_row("SELECT (SELECT count(*) FROM letture) + (SELECT count(*) FROM appunti) + (SELECT count(*) FROM sedute) + (SELECT count(*) FROM personali) + (SELECT count(*) FROM impostazioni WHERE chiave LIKE '%@%')", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 3);
}

#[test]
fn a_wish_is_of_who_wants_it() {
    let l = lib();
    let mine = l.book(json!({ "titolo": "Lo voglio io", "is_desiderata": 1 }));
    let anna = person(&l, json!({ "nome": "Anna" }));
    sits(&l, Some(anna));
    let hers = l.book(json!({ "titolo": "Lo vuole Anna", "is_desiderata": 1 }));
    assert_eq!(l.titles("/api/books?desiderata=1"), ["Lo vuole Anna"]);
    assert_eq!(l.get("/api/overview")["totali"]["desiderata"], 1);
    l.put(&format!("/api/books/{mine}/wish"), json!({ "desidera": true }));
    assert_eq!(l.titles("/api/books?desiderata=1&sort=titolo"), ["Lo voglio io", "Lo vuole Anna"]);
    sits(&l, None);
    assert_eq!(l.titles("/api/books?desiderata=1"), ["Lo voglio io"]);
    assert_eq!(l.titles("/api/books?desiderata=casa").len(), 2);
    assert_eq!(l.get("/api/stats")["desiderata"], 1);
    l.put(&format!("/api/books/{hers}"), json!({ "is_desiderata": 0 }));
    assert_eq!(l.no("PUT", &format!("/api/books/{hers}/wish"), json!({ "desidera": true })).0, 409);
}

#[test]
fn a_person_has_a_name_a_level_and_an_age() {
    let l = lib();
    let a = person(&l, json!({ "nome": "  Anna  Bianchi " }));
    let p = l.get("/api/readers")["items"][0].clone();
    assert!(p["nome"] == "Anna Bianchi" && p["livello"] == "guarda" && p["eta"].is_null(), "{p}");
    for b in [json!({ "nome": " " }), json!({}), json!({ "nome": "ANNA bianchi" }), json!({ "nome": "x", "livello": "tutto" }), json!({ "nome": "x", "eta": 200 }), json!({ "nome": "x", "eta": "dieci" })] { assert_eq!(l.no("POST", "/api/readers", b).0, 422); }
    let p = l.put(&format!("/api/readers/{a}"), json!({ "livello": "gestisce", "eta": "12" }));
    assert!(p["nome"] == "Anna Bianchi" && p["livello"] == "gestisce" && p["eta"] == 12, "{p}");
    assert_eq!(l.no("PUT", "/api/readers/now", json!({ "id": 99 })).0, 404);
}

#[test]
fn an_age_is_read_in_every_way_it_is_written() {
    for (s, n) in [("12+", Some(12)), ("FSK 16", Some(16)), ("PEGI 16", Some(16)), ("VM14", Some(14)), ("V.M. 14", Some(14)), ("14+", Some(14)), ("PG-13", Some(13)), ("NC-17", Some(17)), ("per tutti", Some(0)), ("T (per tutti)", Some(0)), ("Tous publics", Some(0)), ("R", Some(17)), ("Rated R", Some(17)), ("Rated: PG", Some(8)), ("TV-MA", Some(17)), ("Vietato ai minori di 14 anni", Some(14)), ("Non adatto ai minori di anni 12", Some(12)), ("0+", Some(0)), ("FSK 0", Some(0)), ("0-3 anni", Some(0)), ("Everyone", Some(0)), ("ESRB: E", Some(0)), ("Adulti, violenza", Some(18)), ("PEGI 12 / ESRB M", Some(17)), ("PEGI 16 / ESRB AO", Some(18)), ("PEGI 3, ESRB T", Some(13)), ("PEGI 7 - Teen", Some(13)), ("12-M", Some(17)), ("R 15", Some(17)), ("PEGI 18 / ESRB T", Some(18)), ("PEGI 7", Some(7)),
        ("T", Some(13)), ("ESRB: T", Some(13)), ("Teen", Some(13)), ("M", Some(17)), ("Mature 17+", Some(17)), ("AO", Some(18)), ("Adults only", Some(18)), ("TV-Y7", Some(7)), ("8-99", Some(8)), ("da 10 a 99 anni", Some(10)), ("U", Some(0)), ("E10+", Some(10)), ("", None), ("  ", None)] {
        assert_eq!(pinakes_core::readers::age(s), n, "{s}");
    }
    // written, and not understood: nobody with an age may see it
    for s in ["boh", "NR", "VM", "Unrated", "1980", "non adatto", "Non per tutti", "Not for everyone", "Violenza e sesso", "Violenza e", "Rated R for violence", "PG for language", "Sconsigliato a T", "Pas pour tous publics", "G non adatto", "Livello 0", "ESRB: boh", "FSK:"] { assert_eq!(pinakes_core::readers::age(s), Some(pinakes_core::readers::UNREAD), "{s}"); }
}

#[test]
fn a_classification_nobody_understands_hides_the_item_and_says_so() {
    let l = lib();
    let film = |t: &str, e: &str| l.book(json!({ "titolo": t, "tipo_media": "dvd", "classificazione_eta": e }));
    let (odd, teen, none) = (film("Strano", "boh"), film("Ragazzi", "T"), film("Senza", ""));
    let leo = person(&l, json!({ "nome": "Leo", "eta": 99 }));
    let why = |b: i64| l.get(&format!("/api/books/{b}/hidden"))["items"][0].clone();
    assert!(why(odd)["per_eta"] == 1 && why(odd)["eta_ignota"] == 1, "{}", why(odd));
    assert!(why(teen)["per_eta"] == 0 && why(none)["per_eta"] == 0 && why(none)["eta_ignota"] == 0);
    l.put(&format!("/api/readers/{leo}"), json!({ "eta": 12 }));
    assert!(why(teen)["per_eta"] == 1 && why(teen)["eta_ignota"] == 0, "{}", why(teen));
    // with no age written for the person, no classification hides anything
    l.put(&format!("/api/readers/{leo}"), json!({ "eta": "" }));
    assert!(why(odd)["per_eta"] == 0 && why(odd)["eta_ignota"] == 0);
}

#[test]
fn two_items_made_one_keep_what_everybody_wrote() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "Emma" })), l.book(json!({ "titolo": "Emma" })));
    let anna = person(&l, json!({ "nome": "Anna" }));
    l.put(&format!("/api/books/{b}/hidden"), json!({ "lettori": [anna] }));
    sits(&l, Some(anna));
    l.put(&format!("/api/books/{a}"), json!({ "review": "Bello" }));
    l.put(&format!("/api/books/{b}"), json!({ "rating": 4, "stato_lettura": "letto", "date_read": "2025-01-01", "review": "Un altro" }));
    sits(&l, None);
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    let m = l.get(&format!("/api/books/{a}"));
    assert!(m["rating"].is_null() && m["stato_lettura"] == "da_leggere", "the reading of Anna is not mine: {m}");
    assert_eq!(l.get(&format!("/api/books/{a}/hidden"))["items"][0]["nascosto"], 1);
    sits(&l, Some(anna));
    let m = l.get(&format!("/api/books/{a}"));
    assert!(m["rating"] == 4 && m["stato_lettura"] == "letto" && m["review"] == "Bello", "{m}");
    assert_eq!(l.get(&format!("/api/books/{a}/diary"))["letture"].as_array().unwrap().len(), 1);
}

#[test]
fn everybody_is_in_a_copy_and_comes_back() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Emma", "rating": 1 }));
    let anna = person(&l, json!({ "nome": "Anna", "livello": "presta" }));
    sits(&l, Some(anna));
    l.put(&format!("/api/books/{a}"), json!({ "rating": 4, "stato_lettura": "letto", "date_read": "2025-01-01" }));
    // a copy made while somebody else sits at the computer is of everybody
    let zip = l.file("/api/backup");
    l.del(&format!("/api/readers/{anna}"));
    assert_eq!(l.send("/api/restore", &zip).0, 200);
    assert_eq!(l.get(&format!("/api/books/{a}"))["rating"], 1, "who sits here is not in the copy");
    sits(&l, Some(anna));
    assert_eq!(l.get(&format!("/api/books/{a}"))["rating"], 4);
    assert_eq!(l.get(&format!("/api/books/{a}/diary"))["letture"].as_array().unwrap().len(), 1);
}

/// A view takes no changes: whoever writes in one of these has to name the real table, or the first person of the
/// house who is not its keeper finds an error.
#[test]
fn who_writes_names_the_real_table() {
    let re = regex::Regex::new(r"(?i)\b(?:UPDATE(?: OR \w+)?|(?:INSERT|REPLACE)(?: OR \w+)? INTO|DELETE FROM) +(libri|letture|sedute|appunti|autori|editori|generi|collane|posizioni|raccolte|tag|copie|prestiti|foto|allegati|campi_valori|identificatori|valutazioni|richieste|libri_autori|libri_editori|libri_collane|libri_tag|raccolte_libri)\b[ (]").unwrap();
    for f in std::fs::read_dir("src").unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "rs") && f.file_name() != "db.rs") {
        for (n, l) in std::fs::read_to_string(f.path()).unwrap().lines().enumerate() {
            assert!(!re.is_match(l), "{}:{}: write main.{}", f.path().display(), n + 1, &re.captures(l).unwrap()[1]);
        }
    }
}

#[test]
fn a_tag_that_is_deleted_leaves_its_items_kept_from_the_same_people() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Per grandi" }));
    l.put(&format!("/api/books/{b}/tags"), json!({ "tag": ["adulti"] }));
    let tag = l.get("/api/tags")["items"][0]["id"].clone();
    let lia = l.post("/api/readers", json!({ "nome": "Lia", "livello": "guarda", "tag": [tag] }))["id"].clone();
    let ugo = l.post("/api/readers", json!({ "nome": "Ugo", "livello": "guarda" }))["id"].clone();
    l.del(&format!("/api/tags/{tag}"));
    let h = l.get(&format!("/api/books/{b}/hidden"));
    let of = |i: &Value| h["items"].as_array().unwrap().iter().find(|r| &r["id"] == i).unwrap()["nascosto"].clone();
    assert_eq!((of(&lia), of(&ugo)), (json!(1), json!(0)));
}

#[test]
fn two_items_made_one_are_kept_from_whom_either_was() {
    let l = lib();
    let lia = l.post("/api/readers", json!({ "nome": "Lia", "livello": "guarda", "eta": 10 }))["id"].clone();
    let keep = l.book(json!({ "titolo": "Film", "classificazione_eta": "PER TUTTI" }));
    let other = l.book(json!({ "titolo": "Film", "classificazione_eta": "VM 18" }));
    l.post("/api/books/merge", json!({ "tieni": keep, "altri": [other] }));
    let h = l.get(&format!("/api/books/{keep}/hidden"))["items"][0].clone();
    assert!(h["id"] == lia && h["nascosto"] == 1, "{h}");
}

/// The numbers of the people begin again in every library: what stays on this computer follows the person, not the number.
#[test]
fn what_stays_on_this_computer_does_not_pass_to_another_person_with_the_same_number() {
    let own = |l: &Lib| -> i64 { l.0.db().query_row("SELECT count(*) FROM main.impostazioni WHERE instr(chiave, '@') > 0", [], |r| r.get(0)).unwrap() };
    // a timer, a goal, and an account written as the program would, beside the timer
    let gives = |l: &Lib, who: i64, name: &str| {
        let a = l.book(json!({ "titolo": format!("Libro di {name}") }));
        sits(l, Some(who));
        l.post("/api/timer", json!({ "azione": "avvia", "libro_id": a }));
        l.put("/api/goal/2026", json!({ "n": 12 }));
        l.0.db().execute("INSERT INTO main.impostazioni (chiave, valore) SELECT replace(chiave, 'cronometro', 'mastodon'), ? FROM main.impostazioni WHERE chiave LIKE 'cronometro@%'", [json!({ "nome": name, "chiave": "segreto" }).to_string()]).unwrap();
        assert_eq!(l.get("/api/mastodon")["conto"]["nome"], name);
        sits(l, None);
    };
    let (l, other) = (lib(), lib());
    let (ada, carla) = (person(&l, json!({ "nome": "Ada" })), person(&other, json!({ "nome": "Carla" })));
    assert_eq!(ada, carla);
    gives(&l, ada, "ada");
    let hers = l.file("/api/backup");

    // the same person under another number keeps what is hers
    let moved = lib();
    assert_eq!(moved.send("/api/restore", &hers).0, 200);
    moved.0.db().execute("UPDATE main.lettori SET id = 11", []).unwrap();
    assert_eq!(l.send("/api/restore", &moved.file("/api/backup")).0, 200);
    sits(&l, Some(11));
    assert_eq!(l.get("/api/mastodon")["conto"]["nome"], "ada");
    assert_eq!(l.get("/api/timer")["cronometro"]["libro"]["titolo"], "Libro di ada");
    assert_eq!(l.get("/api/stats?anno=2026")["obiettivo"], 12);

    // the same number, another person: nothing is left for her, nor for anybody
    assert_eq!(l.send("/api/restore", &other.file("/api/backup")).0, 200);
    sits(&l, Some(carla));
    assert!(l.get("/api/mastodon")["conto"].is_null() && l.get("/api/timer")["cronometro"].is_null());
    assert_eq!(own(&l), 0);
    sits(&l, None);

    // nor when a damaged library is put back from a copy, which here is the one of Ada
    gives(&l, carla, "carla");
    let dir = l.1.clone();
    l.0.db().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    // Rescue runs at startup, before SQLite opens the library. Windows locks open files.
    *l.0.db() = rusqlite::Connection::open_in_memory().unwrap();
    pinakes_core::copies::rescue(&dir).unwrap();
    let c = pinakes_core::db::open(&dir.join("biblioteca.db")).unwrap();
    assert_eq!(c.query_row("SELECT nome FROM lettori", [], |r| r.get::<_, String>(0)).unwrap(), "Ada");
    assert_eq!(c.query_row("SELECT count(*) FROM impostazioni WHERE valore LIKE '%segreto%'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

/// Written by number in the first libraries with people: each goes to who had the number there, once.
#[test]
fn what_was_kept_by_number_goes_to_its_person() {
    let l = lib();
    let ada = person(&l, json!({ "nome": "Ada" }));
    {
        let c = l.0.db();
        for (k, v) in [(format!("mastodon@{ada}"), r#"{"nome":"ada"}"#), ("mastodon@99".into(), "{}"), (format!("obiettivo_2026@{ada}"), "7")] { c.execute("INSERT INTO main.impostazioni (chiave, valore) VALUES (?, ?)", [k.as_str(), v]).unwrap(); }
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    }
    let c = pinakes_core::db::open(&l.1.join("biblioteca.db")).unwrap();
    assert_eq!(c.query_row("SELECT count(*) FROM impostazioni i JOIN lettori r ON i.chiave IN ('mastodon@' || r.codice, 'obiettivo_2026@' || r.codice)", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
    drop(c);
    l.del(&format!("/api/readers/{ada}"));
    assert_eq!(l.0.db().query_row("SELECT count(*) FROM impostazioni WHERE instr(chiave, '@') > 0", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn the_queue_the_quotes_and_the_saved_searches_belong_to_one_reader() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Mare" }));
    let b = l.book(json!({ "titolo": "Montagna" }));
    let anna = person(&l, json!({ "nome": "Anna" }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "All’alba", "citazione": 1 }));
    l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "Diario privato" }));
    l.put("/api/browse", json!({ "action": "save", "name": "Casa", "query": "q=mare" }));
    for id in [a, b, b] { l.put("/api/browse", json!({ "action": "add", "id": id })); }
    let mine = l.put("/api/browse", json!({ "action": "up", "id": b }));
    assert_eq!(mine["queue"].as_array().unwrap().len(), 2);
    assert_eq!(mine["queue"][0]["id"], b);
    assert_eq!(l.get("/api/browse/quotes")["items"].as_array().unwrap().len(), 1);
    sits(&l, Some(anna));
    for field in ["queue", "views"] { assert_eq!(l.get("/api/browse")[field], json!([])); }
    assert_eq!(l.get("/api/browse/quotes")["items"], json!([]));
    l.put("/api/browse", json!({ "action": "add", "id": b }));
    l.put(&format!("/api/books/{b}"), json!({ "stato_lettura": "in_lettura" }));
    assert_eq!(l.get("/api/browse")["queue"], json!([]));
    sits(&l, None);
    assert_eq!(l.get("/api/browse")["queue"], mine["queue"]);
    assert_eq!(l.get("/api/browse/quotes?q=alba")["items"][0]["libro_id"], a);
    assert_eq!(l.put("/api/browse", json!({ "action": "forget", "name": "Casa" }))["views"], json!([]));
}

#[test]
fn pending_scans_are_local_deduplicated_and_per_reader() {
    let l = lib();
    let anna = person(&l, json!({ "nome": "Anna" }));
    let path = "/api/scan/queue";
    let saved = l.put(path, json!({ "action": "add", "codes": ["0-306-40615-2", "9780306406157", "9788807900389"] }));
    assert_eq!(saved["items"], json!(["9780306406157", "9788807900389"]));
    sits(&l, Some(anna));
    assert_eq!(l.get(path)["items"], json!([]));
    sits(&l, None);
    assert_eq!(l.get(path), saved);
    assert_eq!(l.put(path, json!({ "action": "remove", "codes": ["0306406152"] }))["items"], json!(["9788807900389"]));
    assert_eq!(l.get("/api/books")["total"], 0);
}

#[test]
fn discovery_and_pauses_follow_the_reader_and_the_current_reading() {
    let l = lib();
    let anna = person(&l, json!({ "nome": "Anna" }));
    l.book(json!({ "titolo": "Un altro" }));
    l.book(json!({ "titolo": "Prima", "collana": "Una storia", "numero_serie": "1", "stato_lettura": "letto" }));
    let b = l.book(json!({ "titolo": "Dopo", "collana": "Una storia", "numero_serie": "2" }));
    let route = "/api/browse/discover";
    let action = |name| l.put("/api/browse", json!({ "action": name, "id": b }));
    assert_eq!(l.get(route)["items"][0]["id"], b);
    action("hide");
    assert_eq!(l.get(route)["hidden"][0]["id"], b);
    sits(&l, Some(anna));
    assert_eq!(l.get(route)["hidden"], json!([]));
    sits(&l, None);
    action("show");
    action("add");
    let path = format!("/api/books/{b}");
    l.put(&path, json!({ "stato_lettura": "in_lettura", "pagina_corrente": 19 }));
    assert_eq!(action("pause")["paused"][0]["id"], b);
    assert_eq!(action("resume")["paused"], json!([]));
    assert_eq!(l.get(&path)["pagina_corrente"], 19);
    action("pause");
    l.put(&path, json!({ "stato_lettura": "letto" }));
    l.put(&path, json!({ "stato_lettura": "in_lettura" }));
    assert_eq!(l.get("/api/browse")["paused"], json!([]));
    l.put(&path, json!({ "stato_lettura": "da_leggere" }));
    assert_eq!(l.get("/api/browse")["queue"], json!([]));
}

#[test]
fn the_lists_name_the_authors_as_their_pages_do() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }] }));
    let b = l.book(json!({ "titolo": "Il vestito", "autori": [{ "nome": "Anna Neri" }, { "nome": "Ada Bianchi" }, { "nome": "Ugo Verdi", "ruolo": "traduttore" }] }));
    l.put(&format!("/api/authors/{}", l.get(&format!("/api/books/{b}"))["autori"][0]["id"]), json!({ "nome": "Anna Neri", "pseudonimo": "A. N." }));
    let c = l.book(json!({ "titolo": "Un fumetto", "autori": [{ "nome": "Leo Rossi", "ruolo": "sceneggiatore" }] }));
    let d = l.book(json!({ "titolo": "Anonimo" }));
    for id in [a, b, c, d] { l.put("/api/browse", json!({ "action": "add", "id": id })); }
    let said = |v: &Value| v.as_array().unwrap().iter().map(|x| x["autore"].clone()).collect::<Vec<_>>();
    let who = vec![json!("Umberto Eco"), json!("A. N., Ada Bianchi"), json!("Leo Rossi"), Value::Null];
    assert_eq!(said(&l.get("/api/browse")["queue"]), who);
    for id in [a, b, c, d] { l.put("/api/browse", json!({ "action": "remove", "id": id })); }
    assert_eq!(said(&l.get("/api/browse/discover")["items"]), who);
    l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "Una frase", "citazione": 1 }));
    assert_eq!(said(&l.get("/api/browse/quotes")["items"]), [json!("A. N., Ada Bianchi")]);
}
