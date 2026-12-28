//! Looking for words inside the digital books: the index beside the library, how it is built and what it answers.
mod common;
use common::*;
use serde_json::{json, Value};

const STATE: &str = "/api/digital/index";
const STEP: &str = "/api/digital/index/step";

fn enc(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }
fn search(l: &Lib, q: &str) -> Value { l.get(&format!("/api/digital/search?q={}", enc(q))) }
fn found(l: &Lib, q: &str) -> i64 { search(l, q)["total"].as_i64().unwrap() }
/// Reads until nothing is left.
fn build(l: &Lib) -> Value {
    for _ in 0..200 { let v = l.post(STEP, Value::Null); if v["finito"] == true { return v; } }
    panic!("the reading never ends");
}
/// A record with one of the fixtures: (record, file).
fn with(l: &Lib, n: &str, title: &str) -> (i64, i64) {
    let b = l.book(json!({ "titolo": title }));
    (b, l.post("/api/digital", json!({ "libro_id": b, "percorso": fixtures().join(n) }))["id"].as_i64().unwrap())
}
/// A record with an EPUB of these chapters: (record, file). `locked`: as a shop would sell it.
fn epub_of(l: &Lib, name: &str, parts: &[&str], locked: bool) -> (i64, i64) {
    use std::io::Write;
    let path = l.1.join(format!("{name}.epub"));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let mut put = |n: &str, s: &str| { z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(s.as_bytes()).unwrap(); };
    put("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"l.opf\"/></rootfiles></container>");
    if locked { put("META-INF/encryption.xml", "<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#aes128-cbc\"/></EncryptedData></encryption>"); }
    let ids = |f: &dyn Fn(usize) -> String| (0..parts.len()).map(f).collect::<String>();
    put("l.opf", &format!("<package><metadata><title>{name}</title></metadata><manifest>{}</manifest><spine>{}</spine></package>", ids(&|i| format!("<item id=\"c{i}\" href=\"c{i}.xhtml\" media-type=\"application/xhtml+xml\"/>")), ids(&|i| format!("<itemref idref=\"c{i}\"/>"))));
    for (i, s) in parts.iter().enumerate() { put(&format!("c{i}.xhtml"), &format!("<html><head><title>Testata</title><style>p{{color:porpora}}</style></head><body>{s}</body></html>")); }
    z.finish().unwrap();
    let b = l.book(json!({ "titolo": name }));
    (b, l.post("/api/digital", json!({ "libro_id": b, "percorso": path }))["id"].as_i64().unwrap())
}
fn index(l: &Lib) -> rusqlite::Connection { rusqlite::Connection::open(l.1.join("testi.db")).unwrap() }
fn rows(l: &Lib, file: i64) -> i64 { index(l).query_row("SELECT count(*) FROM testo WHERE rowid >= ?1 AND rowid < ?2", [file << 20, (file + 1) << 20], |r| r.get(0)).unwrap() }
/// The passage as it is read, and only its found words.
fn passage(p: &Value) -> (String, Vec<String>) {
    let pieces = p["testo"].as_array().unwrap();
    (pieces.iter().map(|x| x[1].as_str().unwrap()).collect(), pieces.iter().filter(|x| x[0] == true).map(|x| x[1].as_str().unwrap().to_string()).collect())
}

#[test]
fn the_sqlite_of_the_program_keeps_an_index_of_words() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE VIRTUAL TABLE t USING fts5(x, tokenize = \"unicode61 remove_diacritics 2\"); INSERT INTO t VALUES ('Perché la città dormiva');").unwrap();
    let n = |q: &str| c.query_row("SELECT count(*) FROM t WHERE t MATCH ?", [q], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!((n("\"perche\""), n("\"citta dormiva\""), n("\"dorm\"*"), n("\"sveglia\"")), (1, 1, 1, 0));
    let cut: String = c.query_row("SELECT snippet(t, 0, '[', ']', '…', 8) FROM t WHERE t MATCH '\"citta\"'", [], |r| r.get(0)).unwrap();
    assert_eq!(cut, "Perché la [città] dormiva");
}

#[test]
fn the_files_are_read_a_few_at_a_time_and_the_page_knows_how_many_are_left() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Scaffale" }));
    for n in ["pinocchio.epub", "dante.pdf", "canne.fb2", "pascal.mobi", "fumetto.cbz", "zeno.mp3"] { l.post("/api/digital", json!({ "libro_id": b, "percorso": fixtures().join(n) })); }
    let v = l.get(STATE);
    assert!(v["acceso"] == true && v["finito"] == false && v["totale"] == 3 && v["fatti"] == 0 && v["restano"] == 3 && v["altri_formati"] == 2, "{v}");
    assert_eq!(found(&l, "legno"), 0, "nothing was read yet");
    let v = build(&l);
    assert!(v["totale"] == 3 && v["fatti"] == 3 && v["restano"] == 0 && v["cercabili"] == 3 && v["protetti"] == 0 && v["illeggibili"] == 0, "{v}");
    assert!(v["byte"].as_i64().unwrap() > 0 && l.1.join("testi.db").is_file());
    // a step with nothing to do says so, which is how who calls it knows when to stop
    let v = l.post(STEP, Value::Null);
    assert!(v["finito"] == true && v["letti"] == 0, "{v}");
    assert_eq!(l.get(STATE)["fatti"], 3);
    // a file that comes later is the only one that is read
    with(&l, "pinocchio.epub", "Un altro Pinocchio");
    assert_eq!((l.get(STATE)["restano"].clone(), build(&l)["fatti"].clone(), found(&l, "legno")), (json!(1), json!(4), 2));
}

#[test]
fn what_is_found_leads_to_its_chapter_or_page() {
    let l = lib();
    let (b, f) = with(&l, "pinocchio.epub", "Le avventure di Pinocchio");
    let (d, p) = with(&l, "dante.pdf", "Commedia");
    let (c, _) = with(&l, "canne.fb2", "Canne al vento");
    build(&l);
    let v = search(&l, "\"pezzo di legno\"");
    assert!(v["total"] == 1 && v["items"][0]["id"] == b && v["items"][0]["titolo"] == "Le avventure di Pinocchio", "{v}");
    let hit = &v["items"][0]["passi"][0];
    assert!(hit["file"] == f && hit["formato"] == "epub" && hit["si_legge"] == true && hit["parti"].as_i64().unwrap() > 1, "{hit}");
    let (said, lit) = passage(hit);
    assert!(said.to_lowercase().contains("pezzo di legno") && lit == ["pezzo di legno"], "{hit}");
    // the reader finds the same words in the same chapter
    let there = l.get(&format!("/api/digital/{f}/find?q={}", enc(hit["trova"].as_str().unwrap())));
    assert!(there["items"].as_array().unwrap().iter().any(|x| x["parte"] == hit["parte"]), "{there} {hit}");
    // a page of a PDF
    let words = l.get(&format!("/api/digital/{p}/words/1"))["testo"].as_str().unwrap().to_string();
    let word = words.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).find(|w| w.chars().count() > 5 && w.chars().all(char::is_alphabetic)).unwrap();
    let v = search(&l, word);
    let pages: Vec<i64> = v["items"][0]["passi"].as_array().unwrap().iter().map(|x| x["parte"].as_i64().unwrap()).collect();
    assert!(v["items"][0]["id"] == d && pages.contains(&1) && v["items"][0]["passi"][0]["file"] == p, "{word}: {v}");
    // a FictionBook is found, though the program cannot open it at a page
    let v = search(&l, "efix servo");
    assert!(v["total"] == 1 && v["items"][0]["id"] == c && v["items"][0]["passi"][0]["si_legge"] == false, "{v}");
}

#[test]
fn a_sentence_some_words_or_the_beginning_of_one() {
    let l = lib();
    let (a, _) = epub_of(&l, "Uno", &["<h1>La città</h1><p>La città era lon<i>ta</i>na, perché nessuno la cercava.</p><script>var segreto = 1</script>", "<p>Un gatto nero dormiva</p><p>sul tetto.</p>"], false);
    let (b, _) = epub_of(&l, "Due", &["<p>Un nero gatto, e poi basta.</p>"], false);
    build(&l);
    let who = |q: &str| { let mut v: Vec<i64> = search(&l, q)["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect(); v.sort(); v };
    assert_eq!(who("gatto nero"), [a, b], "words in any order");
    assert_eq!(who("\"gatto nero\""), [a], "a sentence as it is written");
    assert_eq!(who("«nero gatto»"), [b]);
    assert_eq!(who("dorm tett"), [a], "the beginning of a word");
    assert_eq!((who("ner gatto"), who("ner* gatto"), who("nero gatto")), (vec![], vec![a, b], vec![a, b]), "a short word is itself alone, unless a star says it goes on");
    assert_eq!(who("\"dorm\""), [] as [i64; 0], "between quotes a word is whole");
    assert_eq!(who("CITTA perche"), [a], "accents and capitals do not matter");
    assert_eq!(who("lontana"), [a], "a word written in two manners is one word");
    assert_eq!((who("dormivasul"), who("\"dormiva sul tetto\"")), (vec![], vec![a]), "one paragraph ends where the next begins: the words are not glued");
    assert_eq!(who("gatto città"), [] as [i64; 0], "all the words are in the same chapter");
    for hidden in ["segreto", "porpora", "testata"] { assert_eq!(who(hidden), [] as [i64; 0], "{hidden} is not on the page"); }
    // what is typed is never a command for the index
    for q in ["\"", "NEAR(gatto nero)", "corpo:gatto", "gatto AND", "gatto OR NOT", "*", "gatto*", "^gatto", "(((", "{gatto}", "gatto - nero", "a", "\"\"", "'; DROP TABLE testo; --"] {
        let (s, v) = l.call("GET", &format!("/api/digital/search?q={}", enc(q)), Value::Null);
        assert!(s == 200 && v["total"].is_number(), "{q}: {s} {v}");
    }
    assert_eq!((who("gatto*"), who("NEAR(gatto nero)")), (vec![a, b], vec![] as Vec<i64>));
    assert_eq!(found(&l, "ga"), 0, "three letters at least");
}

#[test]
fn the_words_of_a_book_are_never_taken_for_a_page() {
    let l = lib();
    let (_, f) = epub_of(&l, "Furbo", &["<p>Il &lt;b&gt;drago&lt;/b&gt; &lt;img src=x onerror=alert(1)&gt; vola \u{e000}alto\u{e001} sul monte.</p>"], false);
    build(&l);
    let v = search(&l, "drago");
    let hit = &v["items"][0]["passi"][0];
    let (said, lit) = passage(hit);
    assert!(hit["file"] == f && lit == ["drago"] && said.contains("<b>drago</b> <img src=x onerror=alert(1)> vola"), "{hit}");
    assert!(!v.to_string().contains('\u{e000}') && !v.to_string().contains('\u{e001}'), "the marks of the index are not in what a book says");
    assert_eq!(passage(&search(&l, "alto")["items"][0]["passi"][0]).1, ["alto"]);
}

#[test]
fn a_protected_file_is_never_read() {
    let l = lib();
    let (_, shop) = epub_of(&l, "Comprato", &["<p>Parola segretissima.</p>"], true);
    let (_, said) = epub_of(&l, "Segnato", &["<p>Parola nascostissima.</p>"], false);
    let (_, free) = epub_of(&l, "Libero", &["<p>Parola liberissima.</p>"], false);
    // one the library says is protected, whatever the file looks like
    rusqlite::Connection::open(l.1.join("biblioteca.db")).unwrap().execute("UPDATE digitali SET protetto = 1 WHERE id = ?", [said]).unwrap();
    let v = build(&l);
    assert!(v["totale"] == 3 && v["fatti"] == 3 && v["protetti"] == 2 && v["cercabili"] == 1, "{v}");
    assert_eq!((found(&l, "segretissima"), found(&l, "nascostissima"), found(&l, "liberissima")), (0, 0, 1));
    assert_eq!((rows(&l, shop), rows(&l, said), rows(&l, free)), (0, 0, 1));
}

#[test]
fn each_person_at_the_computer_looks_in_the_same_books() {
    let l = lib();
    let (a, _) = epub_of(&l, "Di tutti", &["<p>Una lanterna rossa.</p>"], false);
    build(&l);
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].as_i64().unwrap();
    l.put("/api/readers/now", json!({ "id": anna }));
    let v = search(&l, "lanterna");
    assert!(v["total"] == 1 && v["items"][0]["id"] == a, "{v}");
    assert_eq!(l.get(STATE)["fatti"], 1, "and the files are read once for everybody");
}

#[test]
fn the_words_leave_with_their_file_and_with_their_record() {
    let l = lib();
    let (_, f) = epub_of(&l, "Va via il file", &["<p>Una clessidra.</p>"], false);
    let (b, g) = epub_of(&l, "Va via la scheda", &["<p>Una meridiana.</p>"], false);
    let (_, h) = epub_of(&l, "Cambia", &["<p>Un orologio.</p>"], false);
    build(&l);
    assert_eq!((found(&l, "clessidra"), found(&l, "meridiana"), found(&l, "orologio")), (1, 1, 1));
    l.del(&format!("/api/digital/{f}"));
    assert_eq!((found(&l, "clessidra"), rows(&l, f)), (0, 0), "the words go at once, not at the next reading");
    // a record in the bin is not found; emptied, its words go with the next step
    l.del(&format!("/api/books/{b}"));
    assert_eq!(found(&l, "meridiana"), 0);
    l.del(&format!("/api/trash/{b}"));
    // a file that is another one by now is not shown with the words it had, and is read again
    rusqlite::Connection::open(l.1.join("biblioteca.db")).unwrap().execute("UPDATE digitali SET impronta = 'altra' WHERE id = ?", [h]).unwrap();
    assert_eq!(found(&l, "orologio"), 0);
    let v = l.get(STATE);
    assert!(v["totale"] == 1 && v["fatti"] == 0 && v["finito"] == false, "{v}");
    build(&l);
    assert_eq!((found(&l, "orologio"), rows(&l, g), rows(&l, h)), (1, 0, 1));
}

#[test]
fn the_index_is_in_no_copy_and_goes_when_a_library_is_put_back() {
    let l = lib();
    epub_of(&l, "Prima", &["<p>Una bussola d'ottone.</p>"], false);
    build(&l);
    assert_eq!(found(&l, "bussola"), 1);
    let names = |bytes: Vec<u8>| { let z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap(); z.file_names().filter_map(|n| n.ok().map(|n| n.to_string())).collect::<Vec<_>>() };
    let whole = names(l.file("/api/backup?digitali=1"));
    assert!(whole.iter().any(|n| n == "biblioteca.db") && !whole.iter().any(|n| n.contains("testi")), "{whole:?}");
    let told = String::from_utf8_lossy(&l.file("/api/export/json")).to_string();
    assert!(told.contains("Prima") && !told.contains("bussola"), "the words of the books are not in what is exported");
    // a record more, then the library of before: the words read here were of the one that left
    let copy = l.file("/api/backup?digitali=1");
    epub_of(&l, "Dopo", &["<p>Un sestante.</p>"], false);
    build(&l);
    assert_eq!(found(&l, "sestante"), 1);
    assert_eq!(l.send("/api/restore", &copy).0, 200);
    assert!(!l.1.join("testi.db").exists() && !l.1.join("testi.db-wal").exists(), "thrown away, with what stood beside it");
    assert_eq!((found(&l, "sestante"), found(&l, "bussola")), (0, 0));
    build(&l);
    assert_eq!((found(&l, "sestante"), found(&l, "bussola")), (0, 1));
    // and the same with one of the copies the program makes by itself
    let made = l.get("/api/copies")["items"][0]["nome"].as_str().unwrap().to_string();
    l.post("/api/copies/restore", json!({ "nome": made }));
    assert!(!l.1.join("testi.db").exists());
    let kept: Vec<String> = std::fs::read_dir(l.1.join("copie")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(!kept.is_empty() && kept.iter().all(|n| !n.contains("testi")), "{kept:?}");
}

#[test]
fn an_index_of_another_kind_is_made_again() {
    let l = lib();
    epub_of(&l, "Uno", &["<p>Un cannocchiale.</p>"], false);
    build(&l);
    index(&l).execute_batch("PRAGMA user_version = 99").unwrap();
    let v = l.get(STATE);
    assert!(v["fatti"] == 0 && v["restano"] == 1, "{v}");
    assert_eq!((found(&l, "cannocchiale"), build(&l)["fatti"].clone(), found(&l, "cannocchiale")), (0, json!(1), 1));
    // a file that is not an index at all
    for end in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(l.1.join(format!("testi.db{end}"))); }
    std::fs::write(l.1.join("testi.db"), b"questo non e un indice, e nemmeno una base di dati").unwrap();
    assert_eq!((found(&l, "cannocchiale"), build(&l)["fatti"].clone(), found(&l, "cannocchiale")), (0, json!(1), 1));
    // asked to start again
    let v = l.post("/api/digital/index/rebuild", Value::Null);
    assert!(v["fatti"] == 0 && v["restano"] == 1 && found(&l, "cannocchiale") == 0, "{v}");
    build(&l);
    assert_eq!(found(&l, "cannocchiale"), 1);
}

#[test]
fn switched_off_nothing_is_read_and_nothing_is_kept() {
    let l = lib();
    epub_of(&l, "Uno", &["<p>Un astrolabio.</p>"], false);
    build(&l);
    assert_eq!(l.no("PUT", "/api/settings", json!({ "indice_testi": "forse" })).0, 422);
    l.put("/api/settings", json!({ "indice_testi": "0" }));
    assert_eq!(l.get("/api/settings")["indice_testi"], "0");
    let v = l.post(STEP, Value::Null);
    assert!(v["acceso"] == false && v["finito"] == true && v["letti"] == 0, "{v}");
    assert!(!l.1.join("testi.db").exists(), "what was read is not kept");
    let v = search(&l, "astrolabio");
    assert!(v["total"] == 0 && v["acceso"] == false, "{v}");
    assert!(!l.1.join("testi.db").exists(), "and looking for a word does not start it again");
    l.put("/api/settings", json!({ "indice_testi": "1" }));
    build(&l);
    assert_eq!(found(&l, "astrolabio"), 1);
}

#[test]
fn many_records_come_a_page_at_a_time_the_best_first() {
    let l = lib();
    let mut all = vec![];
    for i in 0..23 { all.push(epub_of(&l, &format!("Libro {i:02}"), &[&format!("<p>Il faro numero {i} si vede da lontano, e intorno c'è molto altro da dire che allunga il capitolo senza dire niente del resto.</p>")], false).0); }
    // the one that says it most, in three chapters
    let best = epub_of(&l, "Il libro dei fari", &["<p>Faro, faro, faro: un faro.</p>", "<p>Ancora un faro.</p>", "<p>L'ultimo faro.</p>", "<p>E un faro in più.</p>"], false).0;
    build(&l);
    let v = search(&l, "faro");
    assert!(v["total"] == 24 && v["per"] == 20 && v["page"] == 1 && v["items"].as_array().unwrap().len() == 20, "{v}");
    assert!(v["items"][0]["id"] == best && v["items"][0]["passi"].as_array().unwrap().len() == 3, "at most three passages for a record: {}", v["items"][0]);
    let two = l.get("/api/digital/search?q=faro&page=2");
    let ids = |v: &Value| v["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>();
    let mut seen = [ids(&v), ids(&two)].concat();
    seen.sort();
    all.push(best);
    all.sort();
    assert_eq!(seen, all, "each record once");
    assert_eq!(l.get("/api/digital/search?q=faro&conta=1"), json!({ "total": 24, "altri": false }));
    assert_eq!(l.get("/api/digital/search?q=faro&page=9")["items"], json!([]));
}
