//! The library as one JSON file: whatever the tables are, all of it goes out and all of it comes back.
mod common;
use common::*;
use pinakes_core::{catalog, whole};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn tables(l: &Lib) -> Vec<String> {
    let c = l.0.db();
    let v = catalog::rows(&c, "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'", &[]).unwrap();
    v.iter().map(|x| x["name"].as_str().unwrap().to_string()).collect()
}
/// Every row of every table, as it is in the file of the library. What the program notes of the copies it makes by
/// itself is not of the library: each copy made before an import adds its outcome there.
fn all(l: &Lib) -> BTreeMap<String, Vec<String>> {
    tables(l).into_iter().map(|t| { let mut v: Vec<String> = catalog::rows(&l.0.db(), &format!("SELECT * FROM main.\"{t}\""), &[]).unwrap().iter().filter(|r| r["chiave"] != "copie_verifica").map(Value::to_string).collect(); v.sort(); (t, v) }).collect()
}
/// Says which row is not the same, not all of them.
fn same(a: &BTreeMap<String, Vec<String>>, b: &BTreeMap<String, Vec<String>>) {
    for (t, rows) in a {
        assert_eq!(rows.len(), b[t].len(), "{t}");
        for (x, y) in rows.iter().zip(&b[t]) { assert_eq!(x, y, "{t}"); }
    }
}
fn json_of(l: &Lib, pictures: bool) -> Value { serde_json::from_slice(&l.file(if pictures { "/api/export/json?immagini=1" } else { "/api/export/json" })).unwrap() }
fn take(l: &Lib, v: &Value, run: bool) -> Value { let (s, r) = l.send(&format!("/api/import/json?esegui={}", run as i32), v.to_string().as_bytes()); assert_eq!(s, 200, "{r}"); r }
fn refuse(l: &Lib, v: &Value) -> (u16, Value) { let r = l.send("/api/import/json?esegui=1", v.to_string().as_bytes()); assert!(r.0 >= 400, "{r:?}"); r }

/// A library with something of everything.
fn rich() -> Lib {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" }))["id"].clone();
    let up = l.post("/api/genres", json!({ "nome": "Narrativa" }))["id"].clone();
    let genre = l.post("/api/genres", json!({ "nome": "Romanzo", "parent_id": up }))["id"].clone();
    let a = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613", "autori": [{ "nome": "Umberto Eco" }, { "nome": "Anna Rossi", "ruolo": "traduttore" }], "editori": ["Bompiani"], "genere_id": genre, "posizione_id": shelf,
        "collana": "Oscar", "numero_serie": "3", "copie_totali": 2, "prezzo": 12.9, "value": 0.1, "private_comment": "Regalo di \"zia\"\n🙂", "rating": 4, "identificatori": { "goodreads": "18133" } }));
    let b = l.book(json!({ "titolo": "Kind of Blue", "tipo_media": "disco", "autori": [{ "nome": "Miles Davis" }], "tracce": "So What\nBlue in Green" }));
    l.book(json!({ "titolo": "Baudolino", "autori": [{ "nome": "Umberto Eco" }], "is_desiderata": 1 }));
    let gone = l.book(json!({ "titolo": "Buttato" })); l.del(&format!("/api/books/{gone}"));
    // the last number was given to something that is not there any more
    let last = l.book(json!({ "titolo": "Mai più" })); l.del(&format!("/api/books/{last}")); l.del(&format!("/api/trash/{last}"));
    assert_eq!(l.send(&format!("/api/books/{a}/cover"), PNG).0, 200);
    let k = l.get(&format!("/api/books/{a}"))["esemplari"].clone();
    l.put(&format!("/api/exemplars/{}", k[1]["id"]), json!({ "etichetta": "ETI-1", "nota": "Rovinata" }));
    l.post("/api/loans", json!({ "libro_id": a, "persona": "Marta", "copia_id": k[1]["id"], "data_prestito": "2025-01-01", "data_scadenza": "2025-02-01" }));
    // put off once, wanted by somebody else, and something that belongs to others
    let out = l.get("/api/loans")["items"][0]["id"].clone();
    l.post("/api/loans/renew", json!({ "ids": [out], "scadenza": "2025-03-01" }));
    l.post("/api/bookings", json!({ "libro_id": a, "persona": "Olga" }));
    l.post("/api/borrowed", json!({ "titolo": "Suo", "persona": "Olga", "dal": "2025-01-02" }));
    l.0.db().execute("INSERT INTO amici (nome, indirizzo, tipo) VALUES ('Lia', 'https://example.org/libri/', 'pagina')", []).unwrap();
    l.0.db().execute("INSERT INTO richieste (persona_id, tipo, libro_id, testo) SELECT id, 'prestito', ?, 'Quando torna?' FROM persone LIMIT 1", [b]).unwrap();
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2020-01-01", "fine": "2020-02-01", "voto": 5 }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Stat rosa pristina nomine", "citazione": 1, "pagina": "503" }));
    // it was highlighted in a file: guests must not see it in the new library either
    l.0.db().execute("UPDATE appunti SET da_file = 1", []).unwrap();
    assert!(l.send(&format!("/api/books/{a}/photos"), PNG).0 < 300);
    l.post("/api/collections", json!({ "nome": "Mare", "libri": [a, b] }));
    let who = l.get("/api/authors?q=eco")["items"][0]["id"].clone();
    let known = l.get(&format!("/api/authors/{who}/people/Q12807"));
    l.put(&format!("/api/authors/{who}"), known);
    let top = l.post("/api/archives/units", json!({ "level": "fonds", "reference_code": "F1", "constructed_title": "Carte Eco", "date_start": 1932 }))["id"].clone();
    let unit = l.post("/api/archives/units", json!({ "parent_id": top, "level": "file", "reference_code": "F1/1", "constructed_title": "Lettere" }))["id"].clone();
    let agent = l.post("/api/archives/agents", json!({ "type": "person", "authorised_form": "Eco, Umberto", "autore_id": who }))["id"].clone();
    l.put(&format!("/api/archives/units/{unit}"), json!({ "soggetti": [{ "id": agent, "role": "creator" }] }));
    let place = l.post("/api/archives/places", json!({ "name": "Alessandria", "latitude": 44.913387654321, "longitude": 8.6 }))["id"].clone();
    l.post("/api/archives/activities", json!({ "title": "Insegnamento" }));
    l.post("/api/archives/relations", json!({ "da_tipo": "soggetti", "da_id": agent, "a_tipo": "luoghi", "a_id": place, "ric_predicate": "isAssociatedWithPlace" }));
    assert!(l.send(&format!("/api/archives/units/{unit}/files?nome=a.png"), PNG).0 < 300);
    // a kind, a field, a tag, a file, somebody with a face and a group, a sitting, a place inside others
    let kind = l.post("/api/types", json!({ "nome": "Francobollo", "icona": "bollo" }))["codice"].clone();
    let field = l.post("/api/fields", json!({ "nome": "Dentellatura", "tipo": "numero" }))["id"].clone();
    l.book(json!({ "titolo": "Penny Black", "tipo_media": kind, "tag": ["Rari"], "campi": { field.to_string(): 14 } }));
    assert!(l.send(&format!("/api/books/{a}/attachments?nome=scontrino.txt"), b"12,90").0 < 300);
    let marta = l.get("/api/people")["items"][0]["id"].clone();
    l.put(&format!("/api/people/{marta}"), json!({ "nome": "Marta", "contatti": "marta@example.org", "gruppi": ["Famiglia"] }));
    assert!(l.send(&format!("/api/people/{marta}/photo"), PNG).0 < 300);
    l.post(&format!("/api/books/{a}/sessions"), json!({ "pagine": 12 }));
    l.0.db().execute("INSERT INTO valutazioni (libro_id, fonte, valore, scala, voti, letto_il) VALUES (?, 'imdb', 7.7, 10, 5, '2025-01-01')", [b]).unwrap();
    l.0.db().execute("INSERT INTO libri_collane (libro_id, collana_id, numero_serie) SELECT ?, id, '9' FROM collane", [b]).unwrap();
    catalog::reindex(&l.0.db(), b).unwrap();
    // somebody else at home, with a diary of their own and something they do not see
    let tag = l.get("/api/tags")["items"][0]["id"].clone();
    let anna = l.post("/api/readers", json!({ "nome": "Anna", "livello": "presta", "eta": 14, "tag": [tag] }))["id"].clone();
    l.put(&format!("/api/books/{b}/hidden"), json!({ "lettori": [anna] }));
    l.put("/api/readers/now", json!({ "id": anna }));
    l.put(&format!("/api/books/{a}"), json!({ "rating": 2, "private_comment": "Di Anna" }));
    // and a line in the history of an item, with her name on it
    l.put(&format!("/api/books/{a}"), json!({ "edizione": "Seconda" }));
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2021-01-01", "fine": "2021-02-01", "voto": 1.5 }));
    l.put("/api/readers/now", json!({ "id": null }));
    // two magazines, one after the other, with an issue, a subscription and an article
    let was = l.post("/api/periodicals", json!({ "titolo": "Il Faro vecchio" }))["id"].clone();
    let paper = l.post("/api/periodicals", json!({ "titolo": "Il Faro", "issn": "1234-5679", "periodicita": "mensile", "editori": [{ "nome": "Edizioni del Molo" }], "precedente_id": was }))["id"].clone();
    assert!(l.send(&format!("/api/periodicals/{paper}/logo"), PNG).0 < 300);
    let year = l.post(&format!("/api/periodicals/{paper}/years"), json!({ "anno": 2020 }))["id"].clone();
    let issue = l.post("/api/periodicals/issues", json!({ "annata_id": year, "testata_id": paper, "anno": 2020, "numero": "1", "stato": "posseduto" }))["id"].clone();
    assert!(l.send(&format!("/api/periodicals/issues/{issue}/cover"), PNG).0 < 300);
    assert!(l.send(&format!("/api/periodicals/issues/{issue}/pdf"), b"%PDF-1.4 numero").0 < 300);
    l.post("/api/periodicals/subscriptions", json!({ "testata_id": paper, "fornitore": "Edicola", "scadenza": "2020-12-31", "costo": 40 }));
    let essay = l.post("/api/periodicals/articles", json!({ "titolo": "Il guardiano", "fascicolo_id": issue, "autori": [{ "nome": "Umberto Eco" }] }))["id"].clone();
    assert!(l.send(&format!("/api/periodicals/articles/{essay}/pdf"), b"%PDF-1.4 articolo").0 < 300);
    l.post("/api/news/sources", json!({ "indirizzo": "https://notizie.example/feed.xml", "nome": "Il giornale del molo" }));
    // a move going on, with a box and something in it
    let moving = l.post("/api/moving", json!({ "nome": "Casa nuova", "nota": "Fragile" }))["id"].clone();
    let carton = l.post(&format!("/api/moving/{moving}/boxes"), json!({ "destinazione": "Studio" }))["id"].clone();
    assert_eq!(l.post(&format!("/api/moving/boxes/{carton}/pack"), json!({ "codice": format!("LIB-{b:06}") }))["tipo"], "messo");
    // an author one waits for, and a title of theirs the catalogues spoke of
    let waited = l.post("/api/releases/follow", json!({ "autore_id": who, "dal": "2024-01-01", "lingue": "Italiano" }))["id"].clone();
    l.0.db().execute("INSERT INTO novita (osservato_id, opera, titolo, autori, data, isbn, numero, lingua, fonte, indirizzo, stato) VALUES (?, 'isola del giorno prima|eco umberto|libro', 'L’isola del giorno prima', 'Umberto Eco', '2025', '9788845200000', '1', 'Italiano', 'Open Library', 'https://openlibrary.org/works/OL1W', 'vista')", [waited.as_i64()]).unwrap();
    l.0.db().execute("UPDATE osservati SET controllato_il = '2025-01-01 10:00:00', provato_il = '2025-01-01 10:00:00', esito = '{\"fonti\":[]}', noti = '[1]'", []).unwrap();
    l.put("/api/settings", json!({ "nome": "Casa mia", "giorni_prestito": "20", "discogs_token": "SEGRETO1", "europeana_key": "SEGRETO2", "custom_url": "https://segreto3.example.org" }));
    // something sold for good, one copy of three given away, and a wish that is on its way
    let sold = l.book(json!({ "titolo": "Venduto", "prezzo": 9 }));
    l.post(&format!("/api/books/{sold}/leave"), json!({ "motivo": "venduto", "giorno": "2025-03-03", "a_chi": "Marta", "prezzo": "5,50", "nota": "Al mercatino" }));
    let three = l.book(json!({ "titolo": "Tre copie", "copie_totali": 3, "prezzo": 4 }));
    let last = l.get(&format!("/api/books/{three}"))["esemplari"][2]["id"].clone();
    l.put(&format!("/api/exemplars/{last}"), json!({ "prezzo": "2,50", "nota": "Macchiata" }));
    l.post(&format!("/api/books/{three}/leave"), json!({ "motivo": "regalato", "giorno": "2025-04-04", "a_chi": "Un vicino", "copia_id": last }));
    let wish = l.get("/api/books?desiderata=1")["items"][0]["id"].clone();
    l.put(&format!("/api/books/{wish}/order"), json!({ "acquisto": "in_arrivo", "from_where": "Libreria Centrale", "prezzo": 15, "ordinato_il": "2025-05-01", "atteso_il": "2025-05-09", "nota_ordine": "N. 77" }));
    l.put("/api/settings", json!({ "budget_mese": "100", "budget_anno": "900" }));
    l
}

#[test]
fn no_table_and_no_column_is_forgotten() {
    let l = rich();
    let v = json_of(&l, true);
    for t in tables(&l) {
        if whole::LEFT_OUT.iter().any(|x| x.0 == t) { continue; }
        let rows = v["tabelle"][&t].as_array().unwrap_or_else(|| panic!("the table {t} is not in the file: write it in LEFT_OUT, with the reason, if it has to stay out"));
        let first = rows.first().unwrap_or_else(|| panic!("nothing in {t}: this test must put something in it, or nobody knows whether it comes back"));
        for x in catalog::rows(&l.0.db(), "SELECT name FROM pragma_table_info(?)", &[rusqlite_text(&t)]).unwrap() {
            let col = x["name"].as_str().unwrap();
            assert_ne!(first.get(col).is_some(), whole::DERIVED.iter().any(|(a, b)| (*a == "*" || *a == t) && *b == col), "{t}.{col}");
        }
    }
    let s = v.to_string();
    assert!(!s.contains("SEGRETO") && !s.contains("segreto3") && s.contains("Casa mia"));
    // every column that names a file is one whose file is taken along
    let c = l.0.db();
    for t in catalog::rows(&c, "SELECT m.name AS t, i.name AS c FROM sqlite_master m, pragma_table_info(m.name) i WHERE m.type = 'table' AND i.name IN ('file', 'copertina', 'ritratto', 'immagine', 'foto')", &[]).unwrap() {
        assert!(pinakes_core::copies::PICTURES.contains(&(t["t"].as_str().unwrap(), t["c"].as_str().unwrap())), "{t}");
    }
}
fn rusqlite_text(s: &str) -> rusqlite::types::Value { rusqlite::types::Value::Text(s.into()) }

#[test]
fn an_empty_library_becomes_the_same() {
    let l = rich();
    let v = json_of(&l, true);
    let new = lib();
    new.put("/api/settings", json!({ "vista": "elenco", "discogs_token": "IL MIO" }));
    let before = all(&new);
    let r = take(&new, &v, false);
    assert!(r["vuota"] == true && r["aggiunti"]["libri"] == 7 && r["aggiunti"]["uscite"] == 2 && r["senza_immagine"] == 0, "{r}");
    same(&before, &all(&new));
    take(&new, &v, true);
    let (mut a, mut b) = (all(&l), all(&new));
    // the settings of this computer stay, those of the file come in
    let s = new.get("/api/settings");
    assert!(s["nome"] == "Casa mia" && s["vista"] == "elenco" && s["discogs_token"] == "IL MIO", "{s}");
    a.remove("impostazioni"); b.remove("impostazioni");
    same(&a, &b);
    for n in pinakes_core::copies::covers_of(&l.0.db()).unwrap() { assert_eq!(std::fs::read(l.1.join("copertine").join(&n)).unwrap(), std::fs::read(new.1.join("copertine").join(&n)).unwrap(), "{n}"); }
    // a number that was used is not given again
    assert_eq!(l.book(json!({ "titolo": "Dopo" })), new.book(json!({ "titolo": "Dopo" })));
    // and out again, it is the same file
    let twice = { let new = lib(); take(&new, &v, true); json_of(&new, true) };
    assert_eq!((&twice["tabelle"]["libri"], &twice["immagini"]), (&v["tabelle"]["libri"], &v["immagini"]));
}

#[test]
fn a_library_with_something_in_it_keeps_what_it_has_and_takes_the_rest() {
    let l = rich();
    let v = json_of(&l, true);
    let new = lib();
    // the numbers are other numbers here
    for i in 0..5 { new.book(json!({ "titolo": format!("Mio {i}") })); }
    let mine = new.book(json!({ "titolo": "La rosa", "isbn13": "9788845292613", "autori": [{ "nome": "Eco" }], "private_comment": "Mia nota" }));
    let x = new.book(json!({ "titolo": "Con etichetta" }));
    let k = new.get(&format!("/api/books/{x}"))["esemplari"][0]["id"].clone();
    new.put(&format!("/api/exemplars/{k}"), json!({ "etichetta": "ETI-1" }));
    new.post("/api/collections", json!({ "nome": "Mare", "libri": [mine] }));
    for i in 0..3 { new.post("/api/archives/units", json!({ "level": "fonds", "reference_code": format!("X{i}"), "constructed_title": "Mie carte" })); }
    let before = all(&new);
    let r = take(&new, &v, false);
    // what is in the bin stays out, and so does what left for good: the copy that left alone comes with its record
    assert!(r["vuota"] == false && r["gia"] == 1 && r["aggiunti"]["libri"] == 4 && r["aggiunti"]["uscite"] == 1, "{r}");
    same(&before, &all(&new));
    let copies = new.get("/api/copies")["items"].as_array().unwrap().len();
    assert_eq!(take(&new, &v, true)["aggiunti"], r["aggiunti"]);
    assert!(new.get("/api/copies")["items"].as_array().unwrap().len() >= copies);
    // mine is as it was, with nothing hung on it
    let b = new.get(&format!("/api/books/{mine}"));
    assert_eq!((&b["titolo"], &b["private_comment"], b["autori"].as_array().unwrap().len(), &b["identificatori"], &b["copie_totali"]), (&json!("La rosa"), &json!("Mia nota"), 1, &json!({}), &json!(1)));
    assert_eq!(new.get("/api/loans")["items"], json!([]));
    // the record is new: its votes and its place in the collection that was already here
    let blue = new.get("/api/books?q=blue")["items"][0]["id"].clone();
    let blue = new.get(&format!("/api/books/{blue}"));
    assert_eq!((&blue["valutazioni"][0]["valore"], blue["raccolte"][0]["nome"].as_str(), blue["altre_collane"][0]["nome"].as_str()), (&json!(7.7), Some("Mare"), Some("Oscar")));
    assert_eq!(new.titles("/api/books?q=kind"), ["Kind of Blue"]);
    // papers, people and their relation come along, each with its new number
    let unit = new.get("/api/archives/units?tutti=1&q=Lettere")["items"][0]["id"].clone();
    let u = new.get(&format!("/api/archives/units/{unit}"));
    assert_eq!(u["soggetti"][0]["nome"], "Eco, Umberto");
    let f = u["file"][0]["file"].as_str().unwrap().to_string();
    assert!(unit.as_i64() > Some(3));
    let agent = new.get(&format!("/api/archives/agents/{}", u["soggetti"][0]["id"]));
    assert!(agent["relazioni"].to_string().contains("Alessandria"), "{agent}");
    assert_eq!(new.file(&format!("/api/covers/a{unit}?v={f}")), PNG);
    // so do its kind, its tag and what is written in a field made at home; a place keeps the ones it stands in
    let stamp = new.get("/api/books?q=penny")["items"][0]["id"].clone();
    let stamp = new.get(&format!("/api/books/{stamp}"));
    let kinds = new.get("/api/types")["items"].to_string();
    assert!(kinds.contains("Francobollo") && stamp["tag"][0]["nome"] == "Rari" && stamp["campi"].as_object().unwrap().values().eq([&json!(14)]), "{stamp}");
    assert!(new.get("/api/shelves")["items"].as_array().unwrap().iter().any(|s| s["percorso"] == "Studio · Alta · 2" && s["mensola"] == "2"));
    assert_eq!(new.get("/api/people")["items"][0]["gruppi"], json!(["Famiglia"]));
    assert!(new.get("/api/settings")["nome"].is_null());
    assert_eq!(new.get("/api/borrowed")["items"][0]["persona"], "Olga");
    // the same file once more adds nothing
    let now = all(&new);
    let r = take(&new, &v, true);
    assert_eq!((&r["gia"], &r["aggiunti"]), (&json!(5), &json!({})), "{r}");
    same(&now, &all(&new));
}

#[test]
fn a_library_with_nothing_but_borrowed_things_is_not_an_empty_one() {
    let v = json_of(&rich(), true);
    let new = lib();
    new.post("/api/borrowed", json!({ "titolo": "Di Carla", "persona": "Carla", "dal": "2025-01-02" }));
    assert_eq!(take(&new, &v, true)["vuota"], false);
    let l = new.get("/api/borrowed")["items"].to_string();
    assert!(l.contains("Di Carla") && l.contains("Suo"), "{l}");
    // with new items come who waits for them and how many times their loan was put off
    let x = new.get("/api/loans")["items"][0]["id"].clone();
    assert_eq!(new.get(&format!("/api/loans/{x}"))["rinnovi"], 1);
    assert_eq!(new.get("/api/bookings")["items"][0]["persona"], "Olga");
}

#[test]
fn what_comes_from_outside_is_checked() {
    let l = lib();
    let of = |t: Value| json!({ "formato": "pinakes-desktop", "tabelle": t });
    let before = all(&l);
    assert_eq!(l.send("/api/import/json", b"{\"a\": 1}").0, 422);
    assert_eq!(l.send("/api/import/json", b"titolo;autori").0, 422);
    assert_eq!(l.send("/api/import/json", "[".repeat(100_000).as_bytes()).0, 422);
    assert_eq!(refuse(&l, &json!({ "formato": "pinakes-desktop", "versione": 99, "tabelle": {} })).0, 409);
    for t in [json!({ "libri": [{ "titolo": "" }] }), json!({ "libri": [{ "titolo": { "a": 1 } }] }), json!({ "libri": 3 }), json!({ "libri": [3] }), json!({ "libri": [{ "id": "x", "titolo": "A" }] }),
        json!({ "copie": [{ "libro_id": 9, "numero": 1 }] }), json!({ "libri": [{ "id": 1, "titolo": "A" }, { "id": 1, "titolo": "B" }] })] { assert_eq!(refuse(&l, &of(t.clone())).0, 422, "{t}"); }
    let (_, e) = refuse(&l, &of(json!({ "libri": [{ "titolo": "A" }, { "titolo": "" }] })));
    assert_eq!((&e["data"]["tabella"], &e["data"]["riga"]), (&json!("libri"), &json!(2)));
    same(&before, &all(&l));
    // a file that points outside, keys that would send mine elsewhere, names nobody knows
    let r = take(&l, &json!({ "formato": "pinakes-desktop", "immagini": { "../fuori.png": "AAAA", "1-1.png": "bm9uIMOoIHVuJ2ltbWFnaW5l" }, "tabelle": { "strana": [], "libri": [{ "id": 1, "titolo": "A mano", "copie_totali": 3, "copertina": "../biblioteca.db", "boh": 1 }, { "id": 2, "titolo": "B", "copertina": "1-1.png" }],
        "impostazioni": [{ "chiave": "custom_url", "valore": "https://ladro.example.org" }, { "chiave": "nome", "valore": "Mia" }] } }), true);
    assert_eq!((&r["ignorati"], &r["senza_immagine"]), (&json!(["strana", "libri.boh"]), &json!(1)));
    let b = l.get("/api/books/1");
    assert!(b["copertina"].is_null() && b["esemplari"].as_array().unwrap().len() == 3 && l.titles("/api/books?q=mano") == ["A mano"], "{b}");
    let s = l.get("/api/settings");
    assert!(s["custom_url"].is_null() && s["nome"] == "Mia", "{s}");
    assert!(!l.1.join("fuori.png").exists());
}

#[test]
fn what_a_file_keeps_out_is_not_put_in_the_open_by_joining() {
    let (from, to) = (lib(), lib());
    for l in [&from, &to] { l.post("/api/tags", json!({ "nome": "privato" })); l.book(json!({ "titolo": "Dune", "isbn13": "9788806219352" })); }
    let new = from.book(json!({ "titolo": "Diario" }));
    from.put(&format!("/api/books/{new}/tags"), json!({ "tag": ["privato"] }));
    let tag = from.get("/api/tags")["items"][0]["id"].clone();
    from.put("/api/site", json!({ "tag": [tag] }));
    from.put(&format!("/api/books/{}", new - 1), json!({ "non_pubblicare": 1 }));
    let v: Value = serde_json::from_slice(&from.file("/api/export/json")).unwrap();
    take(&to, &v, true);
    let s = to.get("/api/site");
    assert_eq!((s["totale"].as_i64(), s["titoli"].as_i64()), (Some(2), Some(0)));
    // and a file that says nothing does not open what is shut here
    let mut v = v;
    v["tabelle"]["tag"][0]["fuori_pagina"] = json!(0);
    take(&to, &v, true);
    assert_eq!(to.get("/api/site")["titoli"], 0);
}

#[test]
fn an_item_already_here_stays_kept_from_whom_the_file_keeps_it() {
    let (from, to) = (lib(), lib());
    let ids = |l: &Lib| -> Vec<i64> { ["Dune", "Solaris", "Emma"].iter().zip(["9788806219352", "9788838936562", "9788804668237"]).map(|(t, i)| l.book(json!({ "titolo": t, "isbn13": i }))).collect() };
    let (a, b) = (ids(&from), ids(&to));
    // the tag, and the person, are only in the file; Emma has an age only there
    from.put(&format!("/api/books/{}/tags", a[0]), json!({ "tag": ["adulti"] }));
    from.put(&format!("/api/books/{}", a[2]), json!({ "classificazione_eta": "VM 18" }));
    let tag = from.get("/api/tags")["items"][0]["id"].clone();
    for (n, tag) in [("Lia", json!([tag])), ("Ugo", json!([]))] { from.post("/api/readers", json!({ "nome": n, "livello": "guarda", "eta": 10, "tag": tag })); }
    to.post("/api/readers", json!({ "nome": "Ugo", "livello": "guarda" }));
    let v: Value = serde_json::from_slice(&from.file("/api/export/json")).unwrap();
    take(&to, &v, true);
    let from_whom = |i: i64| -> Vec<String> { let mut v: Vec<String> = to.get(&format!("/api/books/{i}/hidden"))["items"].as_array().unwrap().iter().filter(|r| r["nascosto"] == 1 || !r["per_tag"].is_null() || r["per_eta"] == 1).map(|r| r["nome"].as_str().unwrap().into()).collect(); v.sort(); v };
    assert_eq!((from_whom(b[0]), from_whom(b[1]), from_whom(b[2])), (vec!["Lia".to_string()], vec![], vec!["Lia".into(), "Ugo".into()]));
}

#[test]
fn an_item_already_here_stays_off_the_page_when_a_tag_of_the_file_keeps_it_off() {
    let (from, to) = (lib(), lib());
    let new = |l: &Lib| ["Dune", "Solaris"].iter().zip(["9788806219352", "9788838936562"]).map(|(t, i)| l.book(json!({ "titolo": t, "isbn13": i }))).collect::<Vec<_>>();
    let (a, b) = (new(&from), new(&to));
    from.put(&format!("/api/books/{}/tags", a[0]), json!({ "tag": ["privato"] }));
    from.put("/api/site", json!({ "tag": [from.get("/api/tags")["items"][0]["id"]] }));
    let v: Value = serde_json::from_slice(&from.file("/api/export/json")).unwrap();
    take(&to, &v, true);
    assert_eq!((to.get("/api/site")["titoli"].as_i64(), to.get(&format!("/api/books/{}", b[1]))["non_pubblicare"].as_i64()), (Some(1), Some(0)));
}
