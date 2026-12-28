//! The lock of the window: a password when the program opens, and again when nobody has touched it for a while.
//! While it is shut the door of this computer answers nothing but the lock itself; what has a password of its own
//! (the home network, the keys of the API) and what the program does by itself go on.
mod common;
use common::*;
use pinakes_core::{cli, copies, db, lock, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const WORD: &str = "una parola lunga";
const SHUT: &str = "Pinakes è bloccato.";

/// A library with a lock and something in it, as it is while its owner is at the window.
fn locked() -> Lib {
    let l = lib();
    l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }] }));
    l.put("/api/lock", json!({ "password": WORD }));
    l
}
/// The program that starts on a library that is already there.
fn start(l: &Lib) -> App { App::with(&l.1, Box::new(Recorded(fixtures()))).unwrap() }
fn ask(a: &App, m: &str, p: &str, b: Value) -> (u16, Value) {
    match a.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => (s, v), _ => (200, json!("a file")) }
}
fn status(r: Reply) -> u16 { match r { Reply::Json(s, _) => s, _ => 200 } }
fn sealed(a: &App) -> String { db::setting(&a.db(), lock::KEY).unwrap().unwrap_or_default() }

/// The addresses the tables of the routes know, read from the source: one added tomorrow is tried without anybody
/// remembering it here. `id` and the like become a number; a table that begins further on takes what stands before it.
fn table() -> BTreeSet<(String, String)> {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let arm = regex::Regex::new(r#"\((?P<m>"[A-Z]+"(?:\s*\|\s*"[A-Z]+")*|m|_),\s*\[(?P<p>[^\]]*)\]"#).unwrap();
    let below = regex::Regex::new(r#"\[(?P<p>[^\]]*?),?\s*rest @ \.\.\]\)[^\n]*?(?P<f>\w+)::route\("#).unwrap();
    let piece = |s: &str| -> Option<String> {
        let s = s.trim();
        if s.is_empty() || s.contains("..") { return None; }
        Some(match s.split('"').nth(1) { Some(word) => word.to_string(), None => "1".into() })
    };
    let path = |p: &str| p.split(',').map_while(piece).collect::<Vec<_>>().join("/");
    let routes = std::fs::read_to_string(src.join("routes.rs")).unwrap();
    // the tables kept in other files, with the pieces of the address that lead to them
    let mut under: Vec<(String, String)> = below.captures_iter(&routes).map(|c| (format!("{}.rs", &c["f"]), path(&c["p"]))).collect();
    under.push(("routes.rs".into(), String::new()));
    let mut all = BTreeSet::new();
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&src).unwrap().flatten().map(|f| f.path()).collect();
    files.extend(std::fs::read_dir(src.join("routes")).unwrap().flatten().map(|f| f.path()));
    for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(f).unwrap();
        let before: Vec<&str> = under.iter().filter(|u| u.0 == name).map(|u| u.1.as_str()).collect();
        for c in arm.captures_iter(&text) {
            let methods: Vec<&str> = if c["m"].starts_with('"') { c["m"].split('"').filter(|x| x.chars().all(|l| l.is_ascii_uppercase()) && !x.is_empty()).collect() } else { vec!["GET", "POST", "PUT", "DELETE"] };
            for b in if before.is_empty() { vec![""] } else { before.clone() } {
                let p = [b, &path(&c["p"])].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("/");
                for m in &methods { all.insert((m.to_string(), p.clone())); }
            }
        }
    }
    all
}

#[test]
fn a_library_without_a_lock_is_open() {
    let l = lib();
    let s = l.get("/api/lock");
    assert!(s["chiuso"] == false && s["impostato"] == false && s["lingua"] == "it" && s["attesa"] == 0, "{s}");
    // there is nothing to shut, and nothing to open
    assert_eq!(l.post("/api/lock/close", json!({}))["chiuso"], false);
    assert_eq!(l.post("/api/lock/open", json!({ "password": "qualunque" }))["chiuso"], false);
    assert!(!lock::shut(&l.0) && !lock::set(&l.0));
    l.book(json!({ "titolo": "Aperta" }));
    assert_eq!(ask(&start(&l), "GET", "/api/books", Value::Null).0, 200, "and it starts open");
}

#[test]
fn a_password_has_eight_characters_and_is_kept_stretched() {
    let l = lib();
    for short in ["", "1234567", "sètte ç"] {
        let (s, e) = l.no("PUT", "/api/lock", json!({ "password": short }));
        assert_eq!((s, e.as_str()), (422, "La password deve avere almeno 8 caratteri."), "{short:?}");
    }
    assert_eq!(l.no("PUT", "/api/lock", json!({ "password": "x".repeat(1001) })).0, 422);
    assert!(!lock::set(&l.0));
    assert_eq!(l.put("/api/lock", json!({ "password": WORD }))["impostato"], true);
    let kept = sealed(&l.0);
    assert!(kept.starts_with("210000$") && kept.len() > 150 && !kept.contains(WORD), "{kept}");
    // who has just chosen it is at the window: it does not shut in their face
    let s = l.get("/api/lock");
    assert!(s["chiuso"] == false && s["impostato"] == true, "{s}");
}

#[test]
fn with_a_lock_the_program_starts_shut_and_every_address_is_closed() {
    let l = locked();
    let a = start(&l);
    assert!(lock::shut(&a));
    let all = table();
    assert!(all.len() > 400, "the tables of the routes were not read: {}", all.len());
    for must in [("GET", "books"), ("GET", "settings"), ("PUT", "settings"), ("GET", "timer"), ("GET", "notices"), ("GET", "export/json"), ("GET", "covers/1"), ("PUT", "lock"), ("POST", "lock/remove"), ("GET", "copies")] {
        assert!(all.contains(&(must.0.to_string(), must.1.to_string())), "{must:?} is not in the table");
    }
    let own = |m: &str, p: &str| matches!((m, p), ("GET", "lock") | ("POST", "lock/open") | ("POST", "lock/close"));
    for (m, p) in all.iter().filter(|(m, p)| !own(m, p)) {
        let (s, v) = ask(&a, m, &format!("/api/{p}"), json!({ "password": WORD, "attuale": WORD, "titolo": "Da fuori" }));
        assert_eq!((s, v["error"].as_str()), (423, Some(SHUT)), "{m} /api/{p}");
        assert!(v.as_object().unwrap().keys().all(|k| k == "error" || k == "data") && v["data"].is_null(), "{m} {p}: {v}");
    }
    // the addresses the pages ask every day, with what they ask of them
    let said: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("answers.json")).unwrap()).unwrap();
    let mut n = 0;
    for k in said.as_object().unwrap().keys() {
        let p = k.split(' ').next().unwrap();
        assert_eq!(ask(&a, "GET", &format!("/api{p}"), Value::Null).0, 423, "{p}");
        n += 1;
    }
    assert!(n > 200, "{n}");
    // and what is written to get around a table
    for p in ["/api/", "/api", "/", "", "/api/lock/", "/api/lock/x", "/api/lock/open/x", "/api/lock/../books", "/api/lock%2f..%2fbooks", "/api//books", "/API/books", "/api/books?x=/api/lock", "/api/covers/1", "/api/covers/1?mini=1", "/api/lock?/../books", "/books", "/api/lock/open/../../books"] {
        for m in ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS", "get"] {
            if own(&m.to_uppercase(), p.split('?').next().unwrap().trim_start_matches("/api/")) { continue; }
            assert_eq!(ask(&a, m, p, json!({})).0, 423, "{m} {p}");
        }
    }
    // nothing was done, and nothing was read
    assert_eq!(a.db().query_row("SELECT count(*), max(titolo) FROM main.libri", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).unwrap(), (1, "Il nome della rosa".into()));
    assert_eq!(sealed(&a), sealed(&l.0));
    // what the screen of the lock is told: shut or not, and how to draw itself
    a.db().execute_batch("INSERT OR REPLACE INTO impostazioni (chiave, valore) VALUES ('tema', 'scuro'), ('accento', '#3366cc'), ('nome', 'Casa Rossi')").unwrap();
    assert_eq!(ask(&a, "GET", "/api/lock", Value::Null), (200, json!({ "chiuso": true, "attesa": 0, "lingua": "it", "tema": "scuro", "accento": "#3366cc" })));
}

#[test]
fn the_password_opens_and_shuts_again() {
    let l = locked();
    let a = start(&l);
    assert_eq!(ask(&a, "GET", "/api/books", Value::Null).0, 423);
    let (s, v) = ask(&a, "POST", "/api/lock/open", json!({ "password": "un'altra parola" }));
    assert_eq!((s, v["error"].as_str(), v["data"]["field"].as_str()), (403, Some("Password sbagliata."), Some("password")));
    for wrong in [json!({}), json!({ "password": 12345678 }), json!({ "password": "" }), json!({ "password": WORD.to_uppercase() }), json!({ "password": format!("{WORD} ") })] {
        assert_eq!(ask(&start(&l), "POST", "/api/lock/open", wrong.clone()).0, 403, "{wrong}");
    }
    assert!(lock::shut(&a), "a wrong word opens nothing");
    assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": WORD })), (200, json!({ "chiuso": false })));
    assert_eq!(ask(&a, "GET", "/api/books", Value::Null).1["items"][0]["titolo"], "Il nome della rosa");
    let s = ask(&a, "GET", "/api/lock", Value::Null).1;
    assert!(s["chiuso"] == false && s["impostato"] == true && s["dopo"] == "" && s["nascosta"] == false, "{s}");
    // shut by hand, or by the page after its minutes: the same door
    assert_eq!(ask(&a, "POST", "/api/lock/close", Value::Null), (200, json!({ "chiuso": true })));
    assert_eq!(ask(&a, "POST", "/api/lock/close", Value::Null), (200, json!({ "chiuso": true })), "twice is the same");
    assert_eq!(ask(&a, "GET", "/api/books", Value::Null).0, 423);
    assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": WORD })).0, 200);
    // the core's own way, for the window that hides
    assert!(lock::close(&a).unwrap() && lock::shut(&a));
}

#[test]
fn wrong_attempts_are_slowed_down() {
    let l = locked();
    let a = start(&l);
    for n in 0..5 { assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": format!("sbagliata {n}") })).0, 403, "{n}"); }
    // from now on not even the right one, until the wait is over
    let (s, v) = ask(&a, "POST", "/api/lock/open", json!({ "password": WORD }));
    assert_eq!((s, v["error"].as_str()), (429, Some("Troppi tentativi: riprova tra qualche minuto.")));
    let wait = v["data"]["attesa"].as_u64().unwrap();
    assert!((55..=60).contains(&wait), "{wait}");
    assert!(lock::shut(&a));
    let wait = ask(&a, "GET", "/api/lock", Value::Null).1["attesa"].as_u64().unwrap();
    assert!((55..=60).contains(&wait), "the screen is told how long: {wait}");
    // the count is of the program that is running: it is not a way to open by starting again, the lock is still there
    assert_eq!(ask(&start(&l), "GET", "/api/books", Value::Null).0, 423);
}

#[test]
fn a_right_password_forgets_the_wrong_ones() {
    let l = locked();
    let a = start(&l);
    for _ in 0..3 {
        for n in 0..4 { assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": format!("sbagliata {n}") })).0, 403); }
        assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": WORD })).0, 200);
        ask(&a, "POST", "/api/lock/close", Value::Null);
    }
}

#[test]
fn a_change_and_a_removal_ask_for_the_present_password() {
    let l = locked();
    let before = sealed(&l.0);
    // four wrong ones in all: the fifth would start the wait
    for present in [json!(null), json!("non è questa")] {
        let (s, v) = l.call("PUT", "/api/lock", json!({ "password": "un'altra parola", "attuale": present }));
        assert_eq!((s, v["error"].as_str(), v["data"]["field"].as_str()), (403, Some("Password sbagliata."), Some("attuale")), "{present}");
        let (s, v) = l.call("POST", "/api/lock/remove", json!({ "attuale": present }));
        assert_eq!((s, v["data"]["field"].as_str()), (403, Some("attuale")), "{present}");
    }
    assert_eq!(sealed(&l.0), before);
    // a new one that is too short is refused before anything is asked of the present one
    assert_eq!(l.no("PUT", "/api/lock", json!({ "password": "corta", "attuale": WORD })).0, 422);
    assert_eq!(l.put("/api/lock", json!({ "password": "un'altra parola", "attuale": WORD }))["impostato"], true);
    assert_ne!(sealed(&l.0), before);
    let a = start(&l);
    assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": WORD })).0, 403, "the old one is gone");
    assert_eq!(ask(&a, "POST", "/api/lock/open", json!({ "password": "un'altra parola" })).0, 200);
    // taken away with the present one: the next start is open
    assert_eq!(ask(&a, "POST", "/api/lock/remove", json!({ "attuale": "un'altra parola" })), (200, json!({ "impostato": false })));
    assert!(sealed(&a).is_empty() && !lock::set(&a));
    assert_eq!(ask(&start(&l), "GET", "/api/books", Value::Null).0, 200);
}

#[test]
fn the_wrong_present_passwords_are_counted_too() {
    let l = locked();
    for _ in 0..5 { assert_eq!(l.no("POST", "/api/lock/remove", json!({ "attuale": "non è questa" })).0, 403); }
    assert_eq!(l.no("POST", "/api/lock/remove", json!({ "attuale": WORD })).0, 429);
    assert_eq!(l.no("PUT", "/api/lock", json!({ "password": "un'altra parola", "attuale": WORD })).0, 429);
    assert!(lock::set(&l.0) && !lock::shut(&l.0), "the window that was open stays open");
}

#[test]
fn the_minutes_and_the_choices_of_this_computer_are_settings() {
    let l = locked();
    for (k, good, bad) in [("blocco_dopo", vec!["1", "10", "720", ""], vec!["0", "721", "-5", "dieci", "1.5"]), ("blocco_nascosta", vec!["1", ""], vec!["2", "sì"]), ("icona_barra", vec!["1", ""], vec!["0", "x"]), ("resta_aperto", vec!["1", ""], vec!["true"])] {
        for v in bad { assert_eq!(l.no("PUT", "/api/settings", json!({ k: v })).0, 422, "{k} {v}"); }
        for v in good { l.put("/api/settings", json!({ k: v })); assert_eq!(l.get("/api/settings")[k].as_str().unwrap_or(""), v, "{k}"); }
    }
    l.put("/api/settings", json!({ "blocco_dopo": "15", "blocco_nascosta": "1" }));
    let s = l.get("/api/lock");
    assert!(s["dopo"] == "15" && s["nascosta"] == true, "{s}");
}

fn rows_of(file: &std::path::Path) -> Vec<String> {
    let c = rusqlite::Connection::open(file).unwrap();
    let v = c.prepare("SELECT chiave FROM impostazioni").unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect();
    v
}
const MINE: [&str; 5] = ["blocco", "blocco_dopo", "blocco_nascosta", "icona_barra", "resta_aperto"];

/// Each door a library leaves from, one by one: the password, and what this computer does with its window, stay here.
#[test]
fn the_password_never_leaves_this_computer() {
    let l = locked();
    l.put("/api/settings", json!({ "blocco_dopo": "10", "blocco_nascosta": "1", "icona_barra": "1", "resta_aperto": "1" }));
    let kept = sealed(&l.0);
    let hidden = |what: &str, text: &str| assert!(!text.contains(&kept) && !text.contains(&kept[7..40]) && !text.contains(WORD), "{what}");
    // 1. the settings the pages read, and what the lock says of itself
    let s = l.get("/api/settings");
    assert!(s.get("blocco").is_none(), "{s}");
    hidden("GET /settings", &s.to_string());
    hidden("GET /lock", &l.get("/api/lock").to_string());
    // 2. nobody writes it as a setting: it goes through the lock, which asks for the present one
    l.put("/api/settings", json!({ "blocco": "", "nome": "Casa" }));
    assert_eq!(sealed(&l.0), kept);
    // 3. the whole copy for another computer
    let z = l.file("/api/backup");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&z)).unwrap();
    let out = l.1.join("da-una-copia.db");
    std::io::copy(&mut zip.by_name("biblioteca.db").unwrap(), &mut std::fs::File::create(&out).unwrap()).unwrap();
    let there = rows_of(&out);
    assert!(there.contains(&"nome".to_string()) && MINE.iter().all(|k| !there.iter().any(|x| x == k)), "{there:?}");
    hidden("backup", &String::from_utf8_lossy(&std::fs::read(&out).unwrap()));
    // 4. the copies the program makes by itself
    let name = copies::make(&l.0, &l.0.db(), "prova").unwrap().unwrap();
    let there = rows_of(&l.1.join("copie").join(&name));
    assert!(MINE.iter().all(|k| !there.iter().any(|x| x == k)), "{there:?}");
    hidden("a copy", &String::from_utf8_lossy(&std::fs::read(l.1.join("copie").join(&name)).unwrap()));
    // 5. the library written as one file of text
    let whole = String::from_utf8(l.file("/api/export/json")).unwrap();
    hidden("JSON", &whole);
    assert!(MINE.iter().all(|k| !whole.contains(&format!("\"{k}\""))) && whole.contains("\"nome\""));
    // 6. the lists for other programs
    for p in ["/api/export?formato=completo", "/api/export?formato=librarything"] { hidden(p, &String::from_utf8_lossy(&l.file(p))); }
    // 7. a library that arrives from another computer does not bring its lock, and does not take away the one here
    let theirs = lib();
    theirs.book(json!({ "titolo": "Di un'altra casa" }));
    assert_eq!(theirs.send("/api/restore", &z).0, 200);
    assert!(!lock::set(&theirs.0) && sealed(&theirs.0).is_empty() && theirs.get("/api/settings")["blocco_dopo"].is_null());
    assert_eq!(ask(&start(&theirs), "GET", "/api/books", Value::Null).0, 200, "it opens without a password");
    let open = theirs.file("/api/backup");
    assert_eq!(l.send("/api/restore", &open).0, 200);
    assert!(sealed(&l.0) == kept && l.get("/api/settings")["blocco_dopo"] == "10" && lock::set(&l.0), "the lock of this computer stays");
    assert_eq!(ask(&start(&l), "GET", "/api/books", Value::Null).0, 423);
    // 8. the same from a file of text, even one written by hand to bring a lock along
    let mut v: Value = serde_json::from_str(&whole).unwrap();
    v["tabelle"]["impostazioni"].as_array_mut().unwrap().push(json!({ "chiave": "blocco", "valore": "1$00$00" }));
    let other = lib();
    assert_eq!(other.send("/api/import/json?esegui=1", v.to_string().as_bytes()).0, 200);
    assert!(!lock::set(&other.0) && sealed(&other.0).is_empty());
}

/// What the program does by itself goes on behind a shut window: it shows nothing to who sits there.
#[test]
fn the_rounds_of_the_program_go_on_behind_the_lock() {
    let l = locked();
    let a = start(&l);
    for (m, p) in [("POST", "/api/copies/external"), ("POST", "/api/folders/scan"), ("POST", "/api/digital/index/step"), ("POST", "/api/news/due"), ("POST", "/api/notices/due")] {
        assert_eq!(ask(&a, m, p, Value::Null).0, 423, "{p}: not from the window");
        assert!(status(a.own(Req::new(m, p, vec![]))) < 300, "{p}: by itself");
    }
    assert!(lock::shut(&a), "and the window is as shut as before");
}

/// A terminal of this computer is not the window: its commands are not behind the lock, and one of them takes it away.
#[test]
fn a_terminal_is_not_behind_the_lock_and_takes_it_away() {
    let l = locked();
    let a = start(&l);
    let run = |a: &App, w: &[&str]| cli::run(a, &w.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|b| String::from_utf8(b).unwrap()).map_err(|e| e.msg);
    assert!(run(&a, &["search", "rosa"]).unwrap().contains("Il nome della rosa"));
    assert!(lock::shut(&a), "a search opens no window");
    assert!(cli::meant(&["unlock".to_string()]) && cli::HELP.contains("unlock"));
    assert!(run(&a, &["unlock", "adesso"]).is_err(), "it takes no words");
    let said = run(&a, &["unlock"]).unwrap();
    let copy = said.trim_end().rsplit('\t').next().unwrap().to_string();
    assert!(said.ends_with('\n') && l.1.join("copie").join(&copy).is_file(), "a copy is made first, and named: {said:?}");
    assert!(!lock::set(&a) && !lock::shut(&a) && sealed(&a).is_empty());
    assert_eq!(ask(&a, "GET", "/api/books", Value::Null).0, 200, "the window that was waiting opens");
    assert_eq!(ask(&start(&l), "GET", "/api/books", Value::Null).0, 200, "and the next start is open");
    // with no lock there is nothing to take away, and it is said
    assert_eq!(run(&a, &["unlock"]).unwrap_err(), "Non c'è nessun blocco da togliere.");
}

/// The lock was taken away while the program was running, by the command above or by hand in the file: the window does not stay shut for ever.
#[test]
fn a_lock_that_is_no_longer_in_the_file_opens_by_itself() {
    let l = locked();
    let a = start(&l);
    a.db().execute("DELETE FROM impostazioni WHERE chiave = 'blocco'", []).unwrap();
    assert_eq!(ask(&a, "GET", "/api/lock", Value::Null).1["chiuso"], false);
    assert_eq!(ask(&a, "GET", "/api/books", Value::Null).0, 200);
}
