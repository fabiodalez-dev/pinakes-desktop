//! What leaves the library for good: sold, given, donated, lost. It is put aside as the bin does, and the bin never sees it.
mod common;
use common::*;
use serde_json::{json, Value};

fn copies_of(l: &Lib) -> Vec<String> { l.get("/api/copies")["items"].as_array().unwrap().iter().map(|x| x["motivo"].as_str().unwrap().to_string()).collect() }
fn left(l: &Lib, q: &str) -> Value { l.get(&format!("/api/left{q}")) }
fn titles(v: &Value) -> Vec<&str> { v["items"].as_array().unwrap().iter().map(|x| x["titolo"].as_str().unwrap()).collect() }
fn leave(l: &Lib, id: i64, b: Value) -> Value { l.post(&format!("/api/books/{id}/leave"), b) }

#[test]
fn what_left_is_put_aside_and_the_bin_never_lists_restores_or_empties_it() {
    let l = lib();
    let sold = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613", "autori": [{ "nome": "Umberto Eco" }], "prezzo": 14 }));
    let thrown = l.book(json!({ "titolo": "Buttato" }));
    let out = leave(&l, sold, json!({ "motivo": "venduto", "giorno": "2024-03-03", "a_chi": "Libreria dell’usato", "prezzo": "12,50", "nota": "Con la sovraccoperta" }));
    assert!(out["id"].is_i64() && out["libro_id"] == sold && out["intero"] == 1, "{out}");
    l.del(&format!("/api/books/{thrown}"));
    assert_eq!(l.no("GET", &format!("/api/books/{sold}"), Value::Null).0, 404, "it is no longer in the collection");
    assert_eq!(l.titles("/api/books"), [] as [&str; 0]);
    // the bin has what was thrown away, and nothing of what left
    assert_eq!(l.titles("/api/books?cestino=1"), ["Buttato"]);
    assert_eq!(l.no("POST", &format!("/api/books/{sold}/restore"), Value::Null).0, 404, "the bin does not bring it back");
    assert_eq!(l.del(&format!("/api/trash/{sold}"))["eliminati"], 0, "nor does it take it away");
    assert_eq!(l.del("/api/trash")["eliminati"], 1);
    let v = left(&l, "");
    assert_eq!(titles(&v), ["Il nome della rosa"]);
    let x = &v["items"][0];
    assert!(x["motivo"] == "venduto" && x["giorno"] == "2024-03-03" && x["a_chi"] == "Libreria dell’usato" && x["prezzo"] == 12.5 && x["nota"] == "Con la sovraccoperta" && x["intero"] == 1 && x["autori"][0]["nome"] == "Umberto Eco", "{x}");
    assert!(v["total"] == 1 && v["totali"]["n"] == 1 && v["totali"]["ricavato"] == 12.5, "{v}");
    // read alone, with how it left
    let one = l.get(&format!("/api/left/{}", out["id"]));
    assert!(one["titolo"] == "Il nome della rosa" && one["isbn13"] == "9788845292613" && one["uscita"]["motivo"] == "venduto" && one["uscita"]["giorno"] == "2024-03-03", "{one}");
    // twice is once
    assert_eq!(l.no("POST", &format!("/api/books/{sold}/leave"), json!({ "motivo": "perso" })).0, 404);
    // only its own page takes it away for good, and a copy is made first
    let before = copies_of(&l).len();
    l.del(&format!("/api/left/{}", out["id"]));
    assert!(copies_of(&l).len() > before && copies_of(&l).contains(&"eliminazione".to_string()), "{:?}", copies_of(&l));
    assert!(left(&l, "")["total"] == 0 && l.no("GET", &format!("/api/left/{}", out["id"]), Value::Null).0 == 404);
    let n: i64 = l.0.db().query_row("SELECT count(*) FROM main.libri", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn what_is_asked_of_a_leaving() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno" }));
    let wish = l.book(json!({ "titolo": "Desiderato", "is_desiderata": 1 }));
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "rubato" })).0, 422);
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({})).0, 422, "why it leaves is always said");
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "giorno": "ieri" })).0, 422);
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "venduto", "prezzo": "-3" })).0, 422);
    assert_eq!(l.no("POST", &format!("/api/books/{wish}/leave"), json!({ "motivo": "perso" })).0, 409, "what was never here cannot leave");
    assert_eq!(l.no("POST", "/api/books/999/leave", json!({ "motivo": "perso" })).0, 404);
    // the day is today when nobody says it
    let out = leave(&l, b, json!({ "motivo": "perso" }));
    assert_eq!(l.get(&format!("/api/left/{}", out["id"]))["uscita"]["giorno"], pinakes_core::catalog::today());
}

#[test]
fn something_on_loan_is_taken_back_first() {
    let l = lib();
    let b = l.book(json!({ "titolo": "In giro" }));
    let loan = l.post("/api/loans", json!({ "libro_id": b, "persona": "Marta", "data_prestito": "2024-01-01" }))["id"].clone();
    let (s, why) = l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "regalato", "a_chi": "Marta" }));
    assert!(s == 409 && why.contains("restituzione"), "{why}");
    l.post(&format!("/api/loans/{loan}/return"), json!({ "data": "2024-02-01" }));
    leave(&l, b, json!({ "motivo": "regalato", "a_chi": "Marta" }));
    // somebody who is among the people is the person, not only a name
    let x = left(&l, "")["items"][0].clone();
    let marta = l.get("/api/people")["items"][0]["id"].clone();
    assert!(x["persona_id"] == marta && x["a_chi"] == "Marta", "{x}");
}

#[test]
fn one_copy_of_several_leaves_and_the_record_stays() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "A" }))["id"].clone();
    let b = l.book(json!({ "titolo": "Tre copie", "copie_totali": 3, "prezzo": 10 }));
    let k = l.get(&format!("/api/books/{b}"))["esemplari"].clone();
    l.put(&format!("/api/exemplars/{}", k[1]["id"]), json!({ "etichetta": "ETI-2", "nota": "Sottolineata", "prezzo": "4,00", "posizione_id": shelf, "condizione": "Buono" }));
    // nobody says which: the last one, of which nothing is written
    let first = leave(&l, b, json!({ "motivo": "donato", "giorno": "2025-05-05", "a_chi": "Biblioteca civica" }));
    assert!(first["intero"] == 0, "{first}");
    let now = l.get(&format!("/api/books/{b}"));
    assert_eq!(now["copie_totali"], 2);
    assert_eq!(now["esemplari"].as_array().unwrap().iter().map(|x| x["numero"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 2]);
    // the one that is named
    let second = leave(&l, b, json!({ "motivo": "venduto", "giorno": "2025-06-06", "prezzo": 3, "copia_id": k[1]["id"] }));
    let now = l.get(&format!("/api/books/{b}"));
    assert!(now["copie_totali"] == 1 && now["esemplari"].as_array().unwrap().len() == 1 && now["deleted_at"].is_null(), "{now}");
    let v = left(&l, "");
    assert!(v["total"] == 2 && v["items"].as_array().unwrap().iter().all(|x| x["intero"] == 0 && x["libro_id"] == b && x["titolo"] == "Tre copie"), "{v}");
    // the only copy left is the item itself
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "copia_id": 999 })).0, 404);
    // it comes back as it was: its code, its note, its price, its place
    let back = l.del(&format!("/api/books/{b}/leave?uscita={}", second["id"]));
    assert_eq!(back["copie_totali"], 2);
    let again = back["esemplari"].as_array().unwrap().iter().find(|x| x["etichetta"] == "ETI-2").unwrap_or_else(|| panic!("{back}")).clone();
    assert!(again["nota"] == "Sottolineata" && again["prezzo"] == 4.0 && again["posizione_id"] == shelf && again["condizione"] == "Buono", "{again}");
    assert_eq!(left(&l, "")["total"], 1);
    // the other one too, and nothing is left on the page of what left
    l.del(&format!("/api/books/{b}/leave?uscita={}", first["id"]));
    assert!(l.get(&format!("/api/books/{b}"))["copie_totali"] == 3 && left(&l, "")["total"] == 0);
    // a copy that is out with somebody stays where it is: the one at home leaves
    let k = l.get(&format!("/api/books/{b}"))["esemplari"].clone();
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Olga", "copia_id": k[2]["id"], "data_prestito": "2025-01-01" }));
    let (s, why) = l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "copia_id": k[2]["id"] }));
    assert!(s == 409 && why.contains("restituzione"), "{why}");
    // the whole item cannot leave while one copy is out
    assert_eq!(l.no("POST", &format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "tutte": 1 })).0, 409);
}

#[test]
fn it_comes_back_as_it_was_unless_its_code_was_given_to_another() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "A" }))["id"].clone();
    let other = l.post("/api/shelves", json!({ "stanza": "Sala", "scaffale": "B" }))["id"].clone();
    let a = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613", "posizione_id": shelf, "stato_lettura": "letto", "rating": 4, "copie_totali": 2 }));
    let b = l.book(json!({ "titolo": "Kind of Blue", "tipo_media": "disco", "posizione_id": other }));
    leave(&l, a, json!({ "motivo": "regalato", "giorno": "2024-03-03", "tutte": 1 }));
    leave(&l, b, json!({ "motivo": "perso" }));
    // «È tornato»: the same record, in the same place
    let back = l.del(&format!("/api/books/{a}/leave"));
    assert!(back["id"] == a && back["posizione_id"] == shelf && back["rating"] == 4.0 && back["stato_lettura"] == "letto" && back["copie_totali"] == 2 && back["esemplari"].as_array().unwrap().len() == 2, "{back}");
    assert_eq!(titles(&left(&l, "")), ["Kind of Blue"]);
    assert_eq!(l.titles("/api/books"), ["Il nome della rosa"]);
    // a place that is no longer there: it comes back with none
    l.del(&format!("/api/shelves/{other}"));
    let back = l.del(&format!("/api/books/{b}/leave"));
    assert!(back["posizione_id"].is_null() && back["titolo"] == "Kind of Blue", "{back}");
    // what never left has nothing to come back from
    assert_eq!(l.no("DELETE", &format!("/api/books/{b}/leave"), Value::Null).0, 404);
    // its ISBN was added again meanwhile: it is said, with the record that has it
    leave(&l, a, json!({ "motivo": "venduto", "tutte": 1 }));
    let twin = l.book(json!({ "titolo": "Il nome della rosa, di nuovo", "isbn13": "9788845292613" }));
    let (s, v) = l.call("DELETE", &format!("/api/books/{a}/leave"), Value::Null);
    assert!(s == 409 && v["data"]["id"] == twin && v["data"]["titolo"] == "Il nome della rosa, di nuovo" && v["error"].as_str().unwrap().contains("codice"), "{v}");
    assert_eq!(left(&l, "")["total"], 1, "and it stays among what left");
}

#[test]
fn adding_again_what_once_left_is_allowed_and_said() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613", "autori": [{ "nome": "Umberto Eco" }] }));
    let c = l.book(json!({ "titolo": "Senza codice", "autori": [{ "nome": "Anna Rossi" }] }));
    assert_eq!(l.get("/api/left/had?isbn=9788845292613")["items"], json!([]));
    let out = leave(&l, a, json!({ "motivo": "venduto", "giorno": "2024-03-03" }));
    leave(&l, c, json!({ "motivo": "perso", "giorno": "2023-01-02" }));
    // by its code, as it is written on the back and as a reader of barcodes gives it
    for q in ["isbn=9788845292613", "isbn=978-88-452-9261-3", "isbn=8845292614", "titolo=IL%20NOME%20della%20rosa"] {
        let v = l.get(&format!("/api/left/had?{q}"));
        assert_eq!(v["items"], json!([{ "id": out["id"], "libro_id": a, "titolo": "Il nome della rosa", "motivo": "venduto", "giorno": "2024-03-03", "intero": 1 }]), "{q}");
    }
    assert_eq!(l.get("/api/left/had?titolo=senza+codice")["items"][0]["motivo"], "perso");
    assert_eq!(l.get("/api/left/had?titolo=Un+altro")["items"], json!([]));
    assert_eq!(l.get("/api/left/had")["items"], json!([]), "nothing asked, nothing said");
    // and it can be added again
    let again = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613" }));
    assert!(again != a && l.titles("/api/books") == ["Il nome della rosa"]);
    assert_eq!(left(&l, "")["total"], 2);
}

#[test]
fn the_page_of_what_left_is_filtered_and_adds_up() {
    let l = lib();
    let marta = l.post("/api/people", json!({ "nome": "Marta" }))["id"].clone();
    for (t, kind, why, day, who, price) in [("Uno", "libro", "venduto", "2024-03-03", json!({ "persona_id": marta }), json!(10)), ("Due", "libro", "venduto", "2025-01-10", json!({ "a_chi": "Mercatino" }), json!("2,50")),
        ("Tre", "disco", "regalato", "2025-02-11", json!({ "a_chi": "marta" }), Value::Null), ("Quattro", "libro", "perso", "2025-07-01", json!({}), Value::Null)] {
        let id = l.book(json!({ "titolo": t, "tipo_media": kind }));
        let mut b = json!({ "motivo": why, "giorno": day, "prezzo": price });
        for (k, v) in who.as_object().unwrap() { b[k] = v.clone(); }
        leave(&l, id, b);
    }
    // the latest first
    assert_eq!(titles(&left(&l, "")), ["Quattro", "Tre", "Due", "Uno"]);
    let v = left(&l, "");
    assert!(v["total"] == 4 && v["totali"]["n"] == 4 && v["totali"]["ricavato"] == 12.5, "{v}");
    assert_eq!(v["anni"], json!([2025, 2024]));
    assert_eq!(v["persone"], json!([{ "id": marta, "nome": "Marta", "n": 2 }]));
    assert_eq!(v["motivi"], json!([{ "id": "venduto", "n": 2 }, { "id": "regalato", "n": 1 }, { "id": "perso", "n": 1 }]));
    let sold = left(&l, "?motivo=venduto");
    assert!(titles(&sold) == ["Due", "Uno"] && sold["totali"]["ricavato"] == 12.5 && sold["total"] == 2, "{sold}");
    let year = left(&l, "?anno=2025");
    assert!(titles(&year) == ["Quattro", "Tre", "Due"] && year["totali"]["ricavato"] == 2.5, "{year}");
    assert_eq!(titles(&left(&l, &format!("?persona={marta}"))), ["Tre", "Uno"]);
    assert_eq!(titles(&left(&l, "?motivo=venduto&anno=2025")), ["Due"]);
    assert_eq!(titles(&left(&l, "?dal=2025-02-01&al=2025-12-31")), ["Quattro", "Tre"]);
    assert_eq!(titles(&left(&l, "?media=disco")), ["Tre"]);
    assert_eq!(titles(&left(&l, "?q=quattro")), ["Quattro"]);
    assert_eq!(l.no("GET", "/api/left?motivo=rubato", Value::Null).0, 422);
    assert_eq!(l.no("GET", "/api/left?anno=duemila", Value::Null).0, 422);
    // the person shown with the name of today
    l.put(&format!("/api/people/{marta}"), json!({ "nome": "Marta Bianchi" }));
    assert_eq!(left(&l, &format!("?persona={marta}"))["items"][0]["persona"], "Marta Bianchi");
}

/// Each row of the figures goes with the question that finds, on the page of what left, as many as it says.
#[test]
fn the_figures_of_what_left_lead_to_what_they_count() {
    let l = lib();
    for (t, kind, why, day, price) in [("Uno", "libro", "venduto", "2024-03-03", json!(10)), ("Due", "libro", "venduto", "2025-01-10", json!(2.5)), ("Tre", "disco", "regalato", "2025-02-11", Value::Null), ("Quattro", "libro", "perso", "2025-07-01", Value::Null)] {
        let id = l.book(json!({ "titolo": t, "tipo_media": kind }));
        leave(&l, id, json!({ "motivo": why, "giorno": day, "prezzo": price }));
    }
    let v = l.get("/api/stats/left");
    assert!(v["totali"]["n"] == 4 && v["totali"]["ricavato"] == 12.5 && v["totali"]["venduti"] == 2, "{v}");
    assert_eq!(v["anni"], json!([{ "nome": "2024", "n": 1, "ricavato": 10.0, "q": { "anno": 2024 } }, { "nome": "2025", "n": 3, "ricavato": 2.5, "q": { "anno": 2025 } }]));
    assert_eq!(v["motivi"]["righe"], json!([{ "nome": "venduto", "n": 2, "ricavato": 12.5, "q": { "motivo": "venduto" } }, { "nome": "perso", "n": 1, "ricavato": 0.0, "q": { "motivo": "perso" } }, { "nome": "regalato", "n": 1, "ricavato": 0.0, "q": { "motivo": "regalato" } }]));
    let found = |q: &Value, more: &str| { let s: Vec<String> = q.as_object().unwrap().iter().map(|(k, x)| format!("{k}={}", x.as_str().map(String::from).unwrap_or_else(|| x.to_string()))).collect(); left(&l, &format!("?{}{more}", s.join("&")))["total"].clone() };
    for x in v["anni"].as_array().unwrap().iter().chain(v["motivi"]["righe"].as_array().unwrap()) { assert_eq!(found(&x["q"], ""), x["n"], "{x}"); }
    // a period and a kind narrow the figures and what they lead to alike
    let v = l.get("/api/stats/left?dal=2025-01-01&al=2025-12-31&media=libro");
    assert!(v["totali"]["n"] == 2 && v["totali"]["ricavato"] == 2.5, "{v}");
    for x in v["anni"].as_array().unwrap().iter().chain(v["motivi"]["righe"].as_array().unwrap()) { assert_eq!(found(&x["q"], "&dal=2025-01-01&al=2025-12-31&media=libro"), x["n"], "{x}"); }
    assert_eq!(l.get("/api/stats/left?dal=2030-01-01")["totali"]["n"], 0);
}

#[test]
fn nothing_that_goes_out_as_a_list_brings_it_back() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613" }));
    l.book(json!({ "titolo": "Resta qui" }));
    leave(&l, a, json!({ "motivo": "venduto", "giorno": "2024-03-03" }));
    // the spreadsheet of everything and the files for Pinakes web have what is in the collection
    let sheet = String::from_utf8(l.file("/api/export?formato=completo")).unwrap();
    assert!(sheet.contains("Resta qui") && !sheet.contains("Il nome della rosa"), "{sheet}");
    let web = l.file("/api/export?formato=web");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(web)).unwrap();
    for i in 0..z.len() {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut s);
        assert!(!s.contains("Il nome della rosa") && !s.contains("9788845292613"), "{s}");
    }
    // a list that names its code makes a record of today: the one that left stays where it is
    let csv = "titolo;isbn13\nIl nome della rosa;9788845292613\n";
    assert_eq!(l.send("/api/import?esegui=1", csv.as_bytes()).0, 200);
    let now = l.get("/api/books?q=9788845292613");
    assert!(now["total"] == 1 && now["items"][0]["id"] != a, "{now}");
    let v = left(&l, "");
    assert!(v["total"] == 1 && v["items"][0]["libro_id"] == a, "{v}");
    // and somebody of the house from whom it was kept does not read it among what left, from a telephone
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    let hidden = l.book(json!({ "titolo": "Non per Anna" }));
    l.put(&format!("/api/books/{hidden}/hidden"), json!({ "lettori": [anna] }));
    leave(&l, hidden, json!({ "motivo": "perso" }));
    assert_eq!(left(&l, "")["total"], 2);
    let _eyes = pinakes_core::readers::As::new(pinakes_core::readers::Who { id: anna.as_i64().unwrap(), limited: true, away: true });
    let ask = |p: &str| pinakes_core::Req::new("GET", p, vec![]);
    let v = pinakes_core::leave::list(&l.0.db(), &ask("/api/left")).unwrap();
    assert!(titles(&v) == ["Il nome della rosa"] && v["totali"]["n"] == 1 && v["motivi"] == json!([{ "id": "venduto", "n": 1 }]), "{v}");
    assert_eq!(pinakes_core::leave::numbers(&l.0.db(), &ask("/api/stats/left")).unwrap()["totali"]["n"], 1);
    assert_eq!(pinakes_core::leave::had(&l.0.db(), &ask("/api/left/had?titolo=Non+per+Anna")).unwrap()["items"], json!([]));
}
