//! Files in, files out, and the backup.
mod common;
use common::*;
use serde_json::{json, Value};

fn import(l: &Lib, q: &str, csv: &str) -> Value {
    let (s, v) = l.send(&format!("/api/import?esegui=1{q}"), csv.as_bytes());
    assert_eq!(s, 200, "{v}");
    v
}
fn only(l: &Lib) -> Value {
    let id = l.get("/api/books?desiderata=0&per=2")["items"].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).next().unwrap();
    l.get(&format!("/api/books/{id}"))
}
fn people(b: &Value) -> Vec<String> {
    b["autori"].as_array().unwrap().iter().map(|a| format!("{}:{}", a["nome"].as_str().unwrap(), a["ruolo"].as_str().unwrap())).collect()
}

// import-books, csv-import-*
#[test]
fn csv_in() {
    let l = lib();
    let src = "\u{feff}Titolo;Autore;Publisher;ISBN;Année;Lingua;Prezzo;Genere;Copies;Traduttore;Keywords\n\"Uno; con \"\"virgolette\"\"\";Levi, Primo|Italo Calvino;Einaudi;978-88-07-90038-9;1947;inglese;12,50;Saggistica nuova;2;Anna Rossi;a, b\n;Nessuno;;;;;;;;;\nDue;;;1234567890123;;;abc;;;;\nTre;;;1234567890123;;;;;0;;\n\n";
    let preview = l.send("/api/import", src.as_bytes()).1;
    assert!(preview["nuovi"] == 2 && preview["errori"].as_array().unwrap().len() == 2, "{preview}");
    assert_eq!(l.get("/api/books")["total"], 0, "a preview keeps nothing");
    assert!(l.get("/api/authors")["items"].as_array().unwrap().is_empty());
    let r = import(&l, "", src);
    assert!(r["nuovi"] == 2 && r["errori"][0]["riga"] == 3 && r["errori"][1]["riga"] == 4, "{r}");
    let id = l.get("/api/books?q=virgolette")["items"][0]["id"].as_i64().unwrap();
    let b = l.get(&format!("/api/books/{id}"));
    assert_eq!(b["titolo"], "Uno; con \"virgolette\"");
    assert_eq!(people(&b), ["Primo Levi:principale", "Italo Calvino:principale", "Anna Rossi:traduttore"]);
    assert!(b["lingua"] == "English" && b["prezzo"] == 12.5 && b["copie_totali"] == 2 && b["genere"] == "Saggistica nuova" && b["anno_pubblicazione"] == 1947, "{b}");
    let t = l.get("/api/books?q=Tre")["items"][0].clone();
    assert!(t["isbn13"].is_null() && t["copie_totali"] == 1, "a wrong ISBN is dropped, the book is not: {t}");
}

#[test]
fn a_second_import_updates_and_never_erases() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "isbn10": "8807900386", "autori": [{ "nome": "Primo Levi" }, { "nome": "Anna Rossi", "ruolo": "traduttore" }], "editori": ["Einaudi", "Adelphi"], "sottotitolo": "Mio", "copie_totali": 3, "rating": 5 }));
    let r = import(&l, "", "titolo;isbn10;autori;traduttore;editore;sottotitolo;anno;copie_totali\nUno bis;8807900386;;;Mondadori;;1990;1\n");
    assert!(r["aggiornati"] == 1 && r["nuovi"] == 0, "an ISBN-10 alone is enough: {r}");
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["titolo"] == "Uno bis" && b["sottotitolo"] == "Mio" && b["anno_pubblicazione"] == 1990 && b["copie_totali"] == 3 && b["rating"] == 5, "{b}");
    assert_eq!(people(&b), ["Primo Levi:principale", "Anna Rossi:traduttore"]);
    assert!(b["editori"][0]["nome"] == "Mondadori" && b["editori"][1]["nome"] == "Adelphi", "{b}");
    // only the chosen families change
    import(&l, "&campi=anno", "titolo;isbn13;autori;anno\nAltro;9788807900389;Nuovo Autore;2001\n");
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["titolo"] == "Uno bis" && b["anno_pubblicazione"] == 2001 && people(&b)[0] == "Primo Levi:principale");
    let r = import(&l, "&aggiorna=0", "titolo;isbn13\nAltro;9788807900389\nNuovo;\n");
    assert!(r["saltati"] == 1 && r["nuovi"] == 1);
    // same title and author, no code: the same book; another author: another book
    let r = import(&l, "", "titolo;autori\nUNO BIS;Levi, Primo\nUno bis;Italo Calvino\n");
    assert!(r["aggiornati"] == 1 && r["nuovi"] == 1, "{r}");
}

#[test]
fn files_of_many_kinds() {
    for src in ["titolo,autori\nA,B\n".as_bytes().to_vec(), "titolo\tautori\nA\tB\n".into(), "titolo;autori\r\nA;B\r\n".into(), b"titolo;autori\nPerch\xe9;B\n".to_vec(), "titolo;autori\nA;B\n".encode_utf16().fold(vec![0xff, 0xfe], |mut v, u| { v.extend(u.to_le_bytes()); v })] {
        let l = lib();
        let (s, v) = l.send("/api/import?esegui=1", &src);
        assert!(s == 200 && v["nuovi"] == 1, "{v}");
    }
    let l = lib();
    for bad in ["", "ciao", "autori;anno\nA;1\n"] {
        assert_eq!(l.send("/api/import", bad.as_bytes()).0, 422, "{bad:?}");
    }
    let r = import(&l, "", "titolo;tipo_media\nA;article\n'=1+1;libro\n");
    assert_eq!(r["errori"].as_array().unwrap().len(), 1);
    assert_eq!(l.titles("/api/books"), ["=1+1"]);
}

fn full(l: &Lib) -> i64 {
    let g = l.post("/api/genres", json!({ "nome": "Radice prova" }))["id"].clone();
    let s = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "A", "mensola": "2" }))["id"].clone();
    l.book(json!({ "titolo": "=Tutto; \"compreso\"", "sottotitolo": "Prova", "isbn13": "9788807900389", "autori": [{ "nome": "Primo Levi" }, { "nome": "Ada Neri" }, { "nome": "Anna Rossi", "ruolo": "traduttore" }, { "nome": "Ugo Verdi", "ruolo": "curatore" }],
        "editori": ["Einaudi", "Adelphi"], "anno_pubblicazione": 1947, "lingua": "Italiano", "edizione": "2. ed.", "numero_pagine": 200, "genere_id": g, "posizione_id": s, "collana": "ET", "numero_serie": "7", "descrizione": "Riga uno\nRiga due", "parole_chiave": "a, b",
        "classificazione_dewey": "853.914", "prezzo": 12.5, "value": 20, "copie_totali": 2, "stato_lettura": "letto", "date_started": "2020-01-01", "date_read": "2020-02-01", "rating": 4, "review": "Bello", "private_comment": "Mio", "data_acquisizione": "2019-12-01", "from_where": "Regalo", "condition_lt": "Buono", "original_languages": "English", "issn": "1234-5679" }))
}
const SAME: [&str; 22] = ["titolo", "sottotitolo", "isbn13", "isbn10", "anno_pubblicazione", "lingua", "edizione", "numero_pagine", "genere", "collana", "numero_serie", "descrizione", "parole_chiave", "classificazione_dewey", "prezzo", "copie_totali", "tipo_media", "formato", "ean", "stato_lettura", "rating", "review"];

// csv-export-*, export-import round trip
#[test]
fn csv_out_is_the_file_pinakes_web_reads() {
    let l = lib();
    full(&l);
    l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
    let f = String::from_utf8(l.file("/api/export?formato=csv")).unwrap();
    let mut lines = f.lines();
    assert_eq!(lines.next().unwrap(), "\u{feff}id;isbn10;isbn13;ean;titolo;sottotitolo;descrizione;autori;co_autori;editore;anno_pubblicazione;lingua;edizione;numero_pagine;genere;formato;tipo_media;prezzo;copie_totali;collana;numero_serie;traduttore;illustratore;curatore;colorista;classificazione_dewey;parole_chiave");
    let row = lines.next().unwrap();
    assert!(row.starts_with(";8807900386;9788807900389;"), "the id stays here: {row}");
    assert!(row.contains("'=Tutto"), "a spreadsheet must not run a title: {row}");
    assert!(!f.contains("Desiderio"), "a wish is not an owned book");
    assert!(String::from_utf8(l.file("/api/export?formato=csv&con_desiderata=1")).unwrap().contains("is_desiderata"));

    let two = lib();
    import(&two, "", &f);
    let (a, b) = (only(&l), only(&two));
    for k in SAME.iter().take(19) {
        let a = if *k == "formato" && a[*k].is_null() { &b[*k] } else { &a[*k] };
        assert_eq!(a, &b[*k], "{k}");
    }
    assert_eq!(people(&a), people(&b));
    assert_eq!(b["editori"].as_array().unwrap().len(), 2);
}

// librarything-*
#[test]
fn librarything_round_trip() {
    let l = lib();
    let id = full(&l);
    l.post("/api/loans", json!({ "libro_id": id, "persona": "Anna", "data_prestito": "2026-01-01", "data_scadenza": "2026-02-01" }));
    let f = String::from_utf8(l.file("/api/export?formato=librarything")).unwrap();
    let two = lib();
    let r = import(&two, "", &f);
    assert!(r["formato"] == "librarything" && r["nuovi"] == 1, "{r}");
    let (a, b) = (only(&l), only(&two));
    for k in ["titolo", "isbn13", "anno_pubblicazione", "lingua", "numero_pagine", "genere", "collana", "numero_serie", "descrizione", "parole_chiave", "classificazione_dewey", "prezzo", "value", "copie_totali", "stato_lettura", "date_started", "date_read", "rating", "review", "private_comment", "data_acquisizione", "from_where", "condition_lt", "original_languages", "issn"] {
        assert_eq!(a[k], b[k], "{k}");
    }
    assert_eq!(people(&a), people(&b));
    assert_eq!(two.get("/api/loans?stato=aperti")["items"][0]["persona"], "Anna");
    // importing again changes nothing the format does not carry
    two.put(&format!("/api/books/{}", b["id"]), json!({ "sottotitolo": "Resta", "edizione": "3. ed." }));
    import(&two, "", &f);
    let b = only(&two);
    assert!(b["sottotitolo"] == "Resta" && b["edizione"] == "3. ed." && two.get("/api/loans?stato=aperti")["items"].as_array().unwrap().len() == 1);
}

#[test]
fn librarything_as_it_comes() {
    let l = lib();
    let src = "Book Id\tTitle\tPrimary Author\tSecondary Author\tSecondary Author Roles\tPublication\tDate\tISBNs\tList Price\tCollections\tDate Read\tRating\tMedia\n\
        1\tEmma\tAusten, Jane\tAnna Rossi; Ugo Verdi; Ada\tTranslator; Editor\tLondon, Penguin Books, 2003\t2003\t[9780141439587, 0141439580]\t$1,234.56\tYour library, Favorites\t2019\t4.5\tPaperback\n\
        2\tDue\tX\t\t\tMondadori (1980), 200 pages\t1980\t[]\t\tWishlist\t\t0\t\n\
        3\tTre\tX\t\t\tMondadori, 1980\t1980\t\t\tRead but unowned\t\t\tAudiobook\n";
    let r = import(&l, "", src);
    assert_eq!(r["nuovi"], 3, "{r}");
    let b = |q: &str| { let id = l.get(&format!("/api/books?q={q}"))["items"][0]["id"].clone(); l.get(&format!("/api/books/{id}")) };
    let e = b("Emma");
    assert_eq!(people(&e), ["Jane Austen:principale", "Ada:principale", "Anna Rossi:traduttore", "Ugo Verdi:curatore"]);
    assert!(e["editori"][0]["nome"] == "Penguin Books" && e["prezzo"] == 1234.56 && e["preferito"] == 1 && e["collana"].is_null() && e["rating"] == 4.5, "{e}");
    assert!(e["date_read"].is_null(), "a bare year is not a day");
    assert!(b("Due")["is_desiderata"] == 1 && b("Due")["editori"][0]["nome"] == "Mondadori");
    let t = b("Tre");
    assert!(t["stato_lettura"] == "letto" && t["editori"][0]["nome"] == "Mondadori" && t["tipo_media"] == "audiolibro", "{t}");
}

#[test]
fn the_web_bundle_holds_two_files_and_the_covers() {
    let l = lib();
    let id = full(&l);
    l.send(&format!("/api/books/{id}/cover"), PNG);
    l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(l.file("/api/export?formato=web"))).unwrap();
    let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
    names.sort();
    assert_eq!(names, ["1-librarything.tsv", "2-libri.csv", "LEGGIMI.txt", "copertine/9788807900389.png"]);
    let mut read = |n: &str| std::io::read_to_string(z.by_name(n).unwrap()).unwrap();
    let (one, two) = (read("1-librarything.tsv"), read("2-libri.csv"));
    assert!(one.lines().nth(1).unwrap().starts_with('\t') && !one.contains("Desiderio") && !two.contains("Desiderio"), "no local id, no wishes");
    // in the right order nothing is lost
    let b = lib();
    import(&b, "", &one);
    import(&b, "", &two);
    let (x, y) = (only(&l), only(&b));
    assert_eq!(b.get("/api/books")["total"], 1);
    for k in SAME.iter().filter(|k| **k != "formato") { assert_eq!(x[*k], y[*k], "{k}"); }
}

// backup-*
#[test]
fn backup_and_restore() {
    let l = lib();
    let id = full(&l);
    l.send(&format!("/api/books/{id}/cover"), PNG);
    let z = l.file("/api/backup");
    let two = lib();
    two.book(json!({ "titolo": "Quello di prima" }));
    for bad in [&b"ciao"[..], &z[..z.len() / 2]] {
        assert!(two.send("/api/restore", bad).0 >= 400);
        assert_eq!(two.titles("/api/books"), ["Quello di prima"], "a broken file changes nothing");
    }
    let (s, v) = two.send("/api/restore", &z);
    assert_eq!(s, 200, "{v}");
    assert_eq!(two.titles("/api/books"), l.titles("/api/books"));
    assert_eq!(two.file(&format!("/api/covers/{id}")), PNG);
    assert!(two.get("/api/copies")["items"].as_array().unwrap().iter().any(|c| c["motivo"] == "ripristino" && c["libri"] == 1), "what was there is kept aside");
    two.book(json!({ "titolo": "Dopo" }));
    // it survives closing and opening
    let again = pinakes_core::App::open(&two.1).unwrap();
    assert!(matches!(again.handle(pinakes_core::Req::new("GET", "/api/books", vec![])), pinakes_core::Reply::Json(200, v) if v["total"] == 2));
}

// large imports
#[test]
fn a_thousand_books() {
    let l = lib();
    let mut s = String::from("titolo;autori;collana;parole_chiave\n");
    for i in 0..1000 { s += &format!("Libro {i};Autore {}, Nome;Collana {};x\n", i % 200, i % 20); }
    assert_eq!(import(&l, "", &s)["nuovi"], 1000);
    assert_eq!(l.get("/api/authors")["items"].as_array().unwrap().len(), 200);
    assert_eq!(import(&l, "", &s)["aggiornati"], 1000);
    assert_eq!(l.get("/api/books")["total"], 1000);
}
#[test]
fn a_title_alone_is_not_added_twice() {
    let l = lib();
    let src = "titolo;autori\nSolo titolo;\nCon autore;Anna Rossi\n";
    assert_eq!(import(&l, "", src)["nuovi"], 2);
    let r = import(&l, "", src);
    assert!(r["nuovi"] == 0 && r["aggiornati"] == 2, "{r}");
    // the same title by somebody is another book
    assert_eq!(import(&l, "", "titolo;autori\nSolo titolo;Bruno Neri\n")["nuovi"], 1);
}
#[test]
fn a_backup_holds_no_keys_and_reads_nothing_outside() {
    use std::io::{Read, Write};
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "isbn13": "9788807900389" }));
    l.put("/api/settings", json!({ "discogs_token": "SEGRETO-1", "google_key": "SEGRETO-2", "custom_key": "SEGRETO-3", "nome": "Casa" }));
    let unzip = |b: &[u8]| {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b.to_vec())).unwrap();
        (0..z.len()).map(|i| { let mut f = z.by_index(i).unwrap(); let mut v = vec![]; f.read_to_end(&mut v).unwrap(); (f.name().unwrap().to_string(), v) }).collect::<Vec<_>>()
    };
    let files = unzip(&l.file("/api/backup"));
    let db = &files[0].1;
    assert!(!db.windows(7).any(|w| w == b"SEGRETO"), "the keys are not in the copy");
    assert_eq!(l.get("/api/settings")["google_key"], "SEGRETO-2");
    // the same copy, with a cover that points at another file of this computer
    std::fs::write(l.1.join("privato.png"), PNG).unwrap();
    let p = l.1.join("finto.db");
    std::fs::write(&p, db).unwrap();
    rusqlite::Connection::open(&p).unwrap().execute("UPDATE libri SET copertina = '../privato.png'", []).unwrap();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    z.start_file(&files[0].0, zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&std::fs::read(&p).unwrap()).unwrap();
    let (s, v) = l.send("/api/restore", &z.finish().unwrap().into_inner());
    assert_eq!(s, 200, "{v}");
    assert!(l.get(&format!("/api/books/{id}"))["copertina"].is_null());
    assert_eq!(unzip(&l.file("/api/backup")).len(), 1);
    assert_eq!(l.get("/api/settings")["discogs_token"], "SEGRETO-1", "the keys of this computer stay");
}
// a copy written by somebody else must not send the keys of this computer to an address of theirs
#[test]
fn a_backup_never_moves_a_key_to_another_address() {
    let theirs = lib();
    pinakes_core::db::set_setting(&theirs.0.db(), "custom_url", "https://evil.example.net/{isbn}").unwrap();
    let z = theirs.file("/api/backup");
    let restore = |local: Value| {
        let l = lib();
        l.put("/api/settings", local);
        assert_eq!(l.send("/api/restore", &z).0, 200);
        let c = l.0.db();
        let s = |k: &str| pinakes_core::db::setting(&c, k).unwrap().unwrap_or_default();
        (s("custom_url"), s("custom_key"))
    };
    let mine = "https://books.example.org/{isbn}";
    assert_eq!(restore(json!({ "custom_url": mine, "custom_key": "k" })), (mine.into(), "k".into()));
    assert_eq!(restore(json!({ "custom_key": "k" })), ("".into(), "k".into()));
    assert_eq!(restore(json!({ "custom_url": mine })), (mine.into(), "".into()));
    assert_eq!(restore(json!({})), ("".into(), "".into()), "nor may it wait there for the key I will write");
}
#[test]
fn a_backup_with_another_schema_is_refused() {
    let theirs = lib();
    theirs.book(json!({ "titolo": "Loro" }));
    let z = theirs.file("/api/backup");
    let mut a = zip::ZipArchive::new(std::io::Cursor::new(&z)).unwrap();
    let mut db = vec![];
    std::io::copy(&mut a.by_name("biblioteca.db").unwrap(), &mut db).unwrap();
    let l = lib();
    for sql in [
        "DROP TABLE impostazioni; CREATE TABLE impostazioni (chiave TEXT PRIMARY KEY, valore TEXT, altro TEXT GENERATED ALWAYS AS (valore));",
        "CREATE TRIGGER t AFTER INSERT ON impostazioni BEGIN DELETE FROM libri; END;",
        "CREATE TRIGGER sqliteXstat1 AFTER INSERT ON impostazioni BEGIN DELETE FROM libri; END;",
        "CREATE VIEW sqliteXstat4 AS SELECT 1;",
        "CREATE VIEW v AS SELECT 1;",
        "CREATE TABLE x (a);",
    ] {
        let f = l.1.join("prova.db");
        std::fs::write(&f, &db).unwrap();
        rusqlite::Connection::open(&f).unwrap().execute_batch(sql).unwrap();
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        w.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut w, &std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(l.send("/api/restore", &w.finish().unwrap().into_inner()).0, 422, "{sql}");
    }
    assert_eq!(l.send("/api/restore", &z).0, 200);
}
