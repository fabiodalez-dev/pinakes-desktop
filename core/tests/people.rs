//! The people who borrow, their cards, the desk and the history.
mod common;
use calamine::Reader;
use common::*;
use pinakes_core::{Reply, Req};
use serde_json::{json, Value};

fn person(l: &Lib, name: &str) -> i64 { l.post("/api/people", json!({ "nome": name }))["id"].as_i64().unwrap() }
fn lend(l: &Lib, b: i64, who: &str, contact: &str) -> i64 { l.post("/api/loans", json!({ "libro_id": b, "persona": who, "contatto": contact, "data_prestito": "2025-03-01" }))["id"].as_i64().unwrap() }

#[test]
fn the_same_name_is_the_same_person() {
    let l = lib();
    let b: Vec<i64> = ["Uno", "Due", "Tre"].iter().map(|t| l.book(json!({ "titolo": t }))).collect();
    lend(&l, b[0], "Niccolò Rossi", "333 1");
    lend(&l, b[1], "NICCOLO  rossi", "nic@example.org");
    let all = l.get("/api/people")["items"].clone();
    assert!(all.as_array().unwrap().len() == 1 && all[0]["fuori"] == 2 && all[0]["contatti"] == "333 1\nnic@example.org", "{all}");
    // with another name in the loan it is of somebody else
    let x = l.get(&format!("/api/loans?libro={}", b[1]))["items"][0]["id"].clone();
    l.put(&format!("/api/loans/{x}"), json!({ "persona": "Elena" }));
    assert_eq!(l.get("/api/people")["items"].as_array().unwrap().len(), 2);
    assert_eq!(l.get(&format!("/api/loans?persona={}", all[0]["id"]))["items"].as_array().unwrap().len(), 1);
    // and what the person is called now is what the loans say
    l.put(&format!("/api/people/{}", all[0]["id"]), json!({ "nome": "Nico Rossi" }));
    assert_eq!(l.get("/api/loans?q=nico+rossi")["items"][0]["persona"], "Nico Rossi");
    assert_eq!(l.get(&format!("/api/books/{}", b[0]))["esemplari"][0]["persona"], "Nico Rossi");
}

#[test]
fn a_person_has_contacts_a_note_a_face_and_groups() {
    let l = lib();
    let p = person(&l, "Anna Bianchi");
    let v = l.put(&format!("/api/people/{p}"), json!({ "contatti": "333\r\nanna@example.org", "nota": "Vicina di casa", "gruppi": ["Famiglia", "Classe 3B", "famiglia"] }));
    assert!(v["contatti"] == "333\nanna@example.org" && v["gruppi"] == json!(["Classe 3B", "Famiglia"]) && v["codice"] == format!("TES-{p:06}"), "{v}");
    let (s, v) = l.send(&format!("/api/people/{p}/photo"), PNG);
    assert_eq!(s, 200, "{v}");
    let face = v["foto"].as_str().unwrap().to_string();
    assert!(!l.file(&format!("/api/covers/p{p}?v={face}")).is_empty());
    assert_eq!(l.send(&format!("/api/people/{p}/photo"), b"testo").0, 422);
    assert_eq!(l.get("/api/people?gruppo=Famiglia")["items"].as_array().unwrap().len(), 1);
    assert_eq!(l.get("/api/people?q=EXAMPLE+anna")["items"].as_array().unwrap().len(), 1);
    // a group with nobody in it is no group
    l.put(&format!("/api/people/{p}"), json!({ "gruppi": ["Famiglia"] }));
    assert_eq!(l.get("/api/people")["gruppi"].as_array().unwrap().len(), 1);
    assert_eq!(l.no("POST", "/api/people", json!({ "nome": "anna bianchi" })).0, 409);
    assert_eq!(l.no("POST", "/api/people", json!({ "nome": " " })).0, 422);
    // all of it is in a backup, the face too, and opening the program again throws nothing away
    let new = lib();
    let (s, r) = new.send("/api/restore", &l.file("/api/backup"));
    assert_eq!(s, 200, "{r}");
    assert_eq!(new.get(&format!("/api/people/{p}")), l.get(&format!("/api/people/{p}")));
    assert!(!new.file(&format!("/api/covers/p{p}?v={face}")).is_empty());
    let again = pinakes_core::App::with(&new.1, Box::new(pinakes_core::scrape::Recorded(fixtures()))).unwrap();
    assert!(new.1.join("copertine").join(&face).is_file());
    drop(again);
}

#[test]
fn a_backup_made_by_others_names_no_file_outside() {
    let l = lib();
    let p = person(&l, "Anna");
    l.0.db().execute("UPDATE persone SET foto = '../../segreto.jpg'", []).unwrap();
    let new = lib();
    assert_eq!(new.send("/api/restore", &l.file("/api/backup")).0, 200);
    assert!(new.get(&format!("/api/people/{p}"))["foto"].is_null());
}

#[test]
fn two_spellings_become_one_person() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "A" })), l.book(json!({ "titolo": "B" })));
    lend(&l, a, "Mario Rossi", "333");
    lend(&l, b, "Rossi Mario", "mario@example.org");
    let id = |n: &str| l.get("/api/people")["items"].as_array().unwrap().iter().find(|p| p["nome"] == n).unwrap()["id"].as_i64().unwrap();
    let (keep, other) = (id("Mario Rossi"), id("Rossi Mario"));
    l.put(&format!("/api/people/{other}"), json!({ "gruppi": ["Colleghi"], "nota": "Terzo piano" }));
    l.send(&format!("/api/people/{other}/photo"), PNG);
    let v = l.post("/api/people/merge", json!({ "tieni": keep, "altri": [other] }));
    assert!(v["fuori"] == 2 && v["contatti"] == "333\nmario@example.org" && v["nota"] == "Terzo piano" && v["gruppi"] == json!(["Colleghi"]) && v["foto"].is_string(), "{v}");
    assert!(l.get("/api/loans")["items"].as_array().unwrap().iter().all(|x| x["persona"] == "Mario Rossi"));
    // who has something cannot be taken away; afterwards the history keeps the name
    assert_eq!(l.no("DELETE", &format!("/api/people/{keep}"), Value::Null).0, 409);
    for x in l.get("/api/loans")["items"].as_array().unwrap() { l.post(&format!("/api/loans/{}/return", x["id"]), json!({})); }
    l.del(&format!("/api/people/{keep}"));
    assert!(l.get("/api/loans")["items"].as_array().unwrap().iter().all(|x| x["persona"] == "Mario Rossi" && x["persona_id"].is_null()));
}

#[test]
fn a_card_then_the_items() {
    let l = lib();
    let p = person(&l, "Anna");
    let b = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788807900389" }));
    let read = |v: Value| l.post("/api/desk", v);
    // without anybody nothing goes out
    assert_eq!(l.no("POST", "/api/desk", json!({ "codice": "9788807900389" })).0, 409);
    assert_eq!(read(json!({ "codice": format!("TES-{p:06}") }))["persona"]["nome"], "Anna");
    assert_eq!(read(json!({ "codice": "anna" }))["persona"]["id"], p);
    assert_eq!(read(json!({ "codice": "Bruno" })), json!({ "tipo": "ignoto", "codice": "Bruno" }));
    let out = read(json!({ "codice": "9788807900389", "persona_id": p, "data_scadenza": "2099-01-01" }));
    assert!(out["tipo"] == "prestato" && out["persona"] == "Anna", "{out}");
    assert_eq!(l.get("/api/loans?stato=aperti")["items"][0]["data_scadenza"], "2099-01-01");
    // the same item read again comes back, whoever is there
    let back = read(json!({ "codice": format!("LIB-{b:06}") }));
    assert!(back["tipo"] == "restituito" && back["prestito"] == out["prestito"] && back["copia"]["persona"] == "Anna", "{back}");
    l.put(&format!("/api/loans/{}", back["prestito"]), json!({ "stato_rientro": "Macchiato" }));
    // and by mistake: it is out again
    l.post(&format!("/api/loans/{}/reopen", back["prestito"]), json!({}));
    let x = l.get("/api/loans?stato=aperti")["items"][0].clone();
    assert!(x["id"] == back["prestito"] && x["stato_rientro"].is_null(), "{x}");
    let place = l.post("/api/shelves", json!({ "scaffale": "A" }))["id"].as_i64().unwrap();
    assert_eq!(l.no("POST", "/api/desk", json!({ "codice": format!("POS-{place:06}") })).0, 422);
}

#[test]
fn a_return_is_undone_only_while_a_copy_is_at_home() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Due copie", "copie_totali": 2 }));
    let k: Vec<i64> = l.get(&format!("/api/books/{b}"))["esemplari"].as_array().unwrap().iter().map(|k| k["id"].as_i64().unwrap()).collect();
    let open = || l.get("/api/loans?stato=aperti")["items"].as_array().unwrap().len();
    let old = l.post("/api/loans", json!({ "libro_id": b, "copia_id": k[1], "persona": "Anna" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/loans/{old}/return"), json!({}));
    // its copy has gone since: the loan no longer says which one it was
    l.del(&format!("/api/exemplars/{}", k[1]));
    let new = lend(&l, b, "Bruno", "");
    assert_eq!(l.no("POST", &format!("/api/loans/{old}/reopen"), json!({})), (409, "Tutte le copie sono già in prestito.".into()));
    assert_eq!(open(), 1, "one copy, one loan");
    // with the copy at home again it is as before
    l.post(&format!("/api/loans/{new}/return"), json!({}));
    l.post(&format!("/api/loans/{old}/reopen"), json!({}));
    assert!(open() == 1 && l.titles("/api/books?disponibili=1").is_empty());
    // and what is in the trash is not out with anybody
    l.post(&format!("/api/loans/{old}/return"), json!({}));
    l.del(&format!("/api/books/{b}"));
    assert_eq!(l.no("POST", &format!("/api/loans/{old}/reopen"), json!({})).0, 404);
    l.post(&format!("/api/books/{b}/restore"), json!({}));
    assert_eq!(open(), 0);
}

#[test]
fn of_several_copies_the_desk_takes_the_right_one() {
    let l = lib();
    let (anna, bruno) = (person(&l, "Anna"), person(&l, "Bruno"));
    let b = l.book(json!({ "titolo": "Tre copie", "copie_totali": 3 }));
    let read = |code: String, who: Option<i64>| l.post("/api/desk", json!({ "codice": code, "persona_id": who }));
    let item = format!("LIB-{b:06}");
    let r = read(item.clone(), Some(anna));
    assert!(r["tipo"] == "scegli" && r["copie"].as_array().unwrap().len() == 3, "{r}");
    assert_eq!(l.post("/api/desk", json!({ "copia_id": r["copie"][1]["copia_id"], "persona_id": anna }))["copia"]["numero"], 2);
    assert_eq!(read(format!("{item}-3"), Some(bruno))["tipo"], "prestato");
    // two are out and nobody said who is here
    assert_eq!(read(item.clone(), None)["copie"].as_array().unwrap().len(), 2);
    // the one Bruno brings back is the one Bruno has
    let r = read(item.clone(), Some(bruno));
    assert!(r["tipo"] == "restituito" && r["copia"]["numero"] == 3, "{r}");
    assert_eq!(read(item, None)["copia"]["numero"], 2);
}

#[test]
fn the_codes_given_here_lead_where_they_say() {
    let l = lib();
    let (b, p) = (l.book(json!({ "titolo": "Uno" })), person(&l, "Anna"));
    let s = l.post("/api/shelves", json!({ "scaffale": "A" }))["id"].as_i64().unwrap();
    let to = |c: String| { let v = l.get(&format!("/api/codes?c={c}")); (v["tipo"].as_str().unwrap().to_string(), v["id"].as_i64().unwrap()) };
    assert_eq!([to(format!("LIB-{b:06}")), to(format!("lib-{b}-1")), to(format!("POS-{s:06}")), to(format!("TES-{p:06}"))], [("libro".into(), b), ("libro".into(), b), ("posto".into(), s), ("persona".into(), p)]);
    for c in ["LIB-999999", "POS-999999", "TES-999999", "LIB-1-9", ""] { assert_eq!(l.no("GET", &format!("/api/codes?c={c}"), Value::Null).0, 404, "{c}"); }
    // nobody else may be called so
    let k = l.get(&format!("/api/books/{b}"))["esemplari"][0]["id"].clone();
    for e in ["POS-1", "tes-000001", "LIB-1"] { assert_eq!(l.no("PUT", &format!("/api/exemplars/{k}"), json!({ "etichetta": e })).0, 422); }
}

#[test]
fn labels_and_cards_with_either_code() {
    let l = lib();
    l.put("/api/settings", json!({ "nome": "Biblioteca di prova" }));
    let (b, p) = (l.book(json!({ "titolo": "Uno" })), person(&l, "Anna"));
    let s = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "A", "mensola": "1" }))["id"].as_i64().unwrap();
    let pages = |pdf: &[u8]| String::from_utf8_lossy(pdf).matches("/Type /Page\n").count().max(String::from_utf8_lossy(pdf).matches("/Type/Page/").count());
    for size in ["25x38", "70x36", "a4-5x13"] {
        for q in [format!("ids={b}"), format!("cosa=scaffali&ids={s}"), format!("cosa=tessere&ids={p}")] {
            let of = |c: &str| l.file(&format!("/api/labels?misura={size}&{q}&codice={c}"));
            let (bars, qr) = (of("barre"), of("qr"));
            assert!(bars.starts_with(b"%PDF") && qr.starts_with(b"%PDF") && bars != qr, "{size} {q}");
        }
    }
    // all the shelves are the ones where things stand: not the room and the bookcase that only hold them
    let (all, one) = (l.file("/api/labels?cosa=scaffali&misura=70x36"), l.file(&format!("/api/labels?cosa=scaffali&misura=70x36&ids={s}")));
    assert_eq!(pages(&all), pages(&one));
    assert_eq!(l.no("GET", "/api/labels?cosa=tessere&ids=999", Value::Null).0, 404);
    assert_eq!(l.no("GET", "/api/labels?cosa=tessere", Value::Null).0, 422);
}

fn told(l: &Lib, q: &str) -> (String, Vec<u8>) {
    match l.0.handle(Req::new("GET", &format!("/api/export/loans?{q}"), vec![])) { Reply::File { name, bytes, .. } => (name, bytes), Reply::Json(s, v) => panic!("{s} {v}"), Reply::Disk { .. } => panic!() }
}

#[test]
fn the_history_on_a_sheet() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "=1+1", "autori": ["Eco"] })), l.book(json!({ "titolo": "Due & <tre>" })));
    let x = lend(&l, a, "Anna", "+39 333");
    l.post(&format!("/api/loans/{x}/return"), json!({ "data": "2025-03-11", "nota_rientro": "Tutto bene" }));
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Bruno", "data_prestito": "2025-06-01", "data_scadenza": "2025-07-01" }));
    let (name, csv) = told(&l, "formato=csv");
    let csv = String::from_utf8(csv).unwrap();
    assert!(name.ends_with(".csv") && csv.lines().count() == 3 && csv.contains(";10;chiuso;") && csv.contains(";scaduto;"), "{csv}");
    assert!(!csv.contains("\n=1+1") && !csv.contains(";+39"), "a formula is only text: {csv}");
    let rows = |q: &str| {
        let (name, bytes) = told(&l, &format!("formato=xlsx&{q}"));
        assert!(name.ends_with(".xlsx"));
        let mut w: calamine::Xlsx<_> = calamine::Xlsx::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(w.worksheet_formula("Prestiti").unwrap().used_cells().next().is_none());
        w.worksheet_range("Prestiti").unwrap().rows().skip(1).map(|r| r[0].to_string()).collect::<Vec<_>>()
    };
    assert_eq!(rows(""), ["'=1+1", "Due & <tre>"]);
    assert_eq!(rows("dal=2025-04-01"), ["Due & <tre>"]);
    assert_eq!(rows("al=2025-04-01").len(), 1);
    let bruno = l.get("/api/people?q=bruno")["items"][0]["id"].clone();
    assert_eq!(rows(&format!("persona={bruno}")), ["Due & <tre>"]);
    assert_eq!(rows(&format!("libro={a}")), ["'=1+1"]);
    assert_eq!(l.no("GET", "/api/export/loans?dal=ieri", Value::Null).0, 422);
}

#[test]
fn who_is_deleted_leaves_only_a_name_in_the_history() {
    let l = lib();
    let (gone, stays) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    let x = lend(&l, gone, "Ada", "333 987654");
    lend(&l, stays, "Bruno", "bruno@example.org");
    l.post(&format!("/api/loans/{x}/return"), json!({}));
    let ada = l.get("/api/people?q=ada")["items"][0]["id"].clone();
    l.del(&format!("/api/people/{ada}"));
    let loan = |b: i64| l.get(&format!("/api/loans?libro={b}"))["items"][0].clone();
    assert!(loan(gone)["persona"] == "Ada" && loan(gone)["contatto"].is_null(), "{}", loan(gone));
    let csv = String::from_utf8(told(&l, "formato=csv").1).unwrap();
    assert!(csv.contains("Ada") && !csv.contains("333 987654"), "{csv}");
    // the others keep theirs
    assert!(loan(stays)["contatto"] == "bruno@example.org" && csv.contains("bruno@example.org"), "{csv}");
}
