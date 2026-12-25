//! Fields and tags made at home, and the files kept with an item.
mod common;
use common::*;
use pinakes_core::{Reply, Req};
use rusqlite::Connection;
use serde_json::{json, Value};

fn field(l: &Lib, b: Value) -> String { l.post("/api/fields", b)["id"].to_string() }
fn code(b: u16) -> bool { b == 200 || b == 201 }

#[test]
fn a_field_of_each_kind_is_written_filtered_and_sorted() {
    let l = lib();
    let text = field(&l, json!({ "nome": "Rilegatura", "tipo": "testo" }));
    let n = field(&l, json!({ "nome": "Spessore", "tipo": "numero" }));
    let day = field(&l, json!({ "nome": "Restaurato il", "tipo": "data" }));
    let yes = field(&l, json!({ "nome": "Sovraccoperta", "tipo": "si_no" }));
    let one = field(&l, json!({ "nome": "Stato del dorso", "tipo": "scelta", "scelte": ["Buono", "Rovinato", "buono", " "] }));
    assert_eq!(l.get("/api/fields")["items"][4]["scelte"], json!(["Buono", "Rovinato"]));
    let a = l.book(json!({ "titolo": "A", "campi": { &text: "Pelle è rossa", &n: "9,5", &day: "2026-03-01", &yes: "1", &one: "rovinato" } }));
    let b = l.book(json!({ "titolo": "B", "campi": { &n: 100, &day: "2025-03-01", &yes: 0, &one: "Buono" } }));
    l.book(json!({ "titolo": "C" }));
    assert_eq!(l.get(&format!("/api/books/{a}"))["campi"], json!({ &text: "Pelle è rossa", &n: 9.5, &day: "2026-03-01", &yes: 1, &one: "Rovinato" }));
    let t = |q: String| { let mut v = l.titles(&format!("/api/books?{q}")); if !q.contains("sort") { v.sort(); } v.join("") };
    assert_eq!(t(format!("campo_{text}=e+ROSSA")), "A");
    assert_eq!(t(format!("campo_{n}=9,5")), "A");
    assert_eq!(t(format!("campo_{n}_da=10")), "B");
    assert_eq!(t(format!("campo_{n}_da=9&campo_{n}_a=50")), "A");
    assert_eq!(t(format!("campo_{day}_a=2025-12-31")), "B");
    assert_eq!((t(format!("campo_{yes}=1")), t(format!("campo_{yes}=0"))), ("A".into(), "B".into()));
    assert_eq!(t(format!("campo_{one}=Buono&q=b")), "B");
    // numbers sort as numbers, and who has none is the last both ways
    assert_eq!((t(format!("sort=campo_{n}")), t(format!("sort=campo_{n}&dir=desc"))), ("ABC".into(), "BAC".into()));
    assert_eq!(t(format!("sort=campo_{day}")), "BAC");
    // the search finds what is written there
    assert_eq!((t("q=pelle".into()), t("q=%22rovinato%22".into())), ("A".into(), "A".into()));
    // one not named stays, an empty one goes
    l.put(&format!("/api/books/{b}"), json!({ "titolo": "B", "campi": { &yes: "" } }));
    assert_eq!(l.get(&format!("/api/books/{b}"))["campi"], json!({ &n: 100, &day: "2025-03-01", &one: "Buono" }));
}

#[test]
fn what_a_field_refuses() {
    let l = lib();
    let n = field(&l, json!({ "nome": "Spessore", "tipo": "numero" }));
    let one = field(&l, json!({ "nome": "Dorso", "tipo": "scelta", "scelte": ["Buono", "Rovinato"] }));
    for (k, v) in [(&n, json!("dieci")), (&n, json!("10 cm")), (&one, json!("così così"))] {
        let (s, x) = l.call("POST", "/api/books", json!({ "titolo": "X", "campi": { k: v } }));
        assert_eq!((s, x["data"]["field"].as_str()), (422, Some(format!("campo_{k}").as_str())), "{x}");
    }
    assert_eq!(l.get("/api/books")["total"], 0, "nothing is kept of an item with a wrong value");
    for b in [json!({ "nome": "spessore", "tipo": "testo" }), json!({ "nome": "Publisher", "tipo": "testo" }), json!({ "nome": "parole chiave", "tipo": "testo" })] { assert_eq!(l.no("POST", "/api/fields", b).0, 409); }
    for b in [json!({ "nome": "", "tipo": "testo" }), json!({ "nome": "Y", "tipo": "immagine" }), json!({ "nome": "Y", "tipo": "scelta" }), json!({ "nome": "Y", "tipo": "testo", "tipo_media": "niente" })] { assert_eq!(l.no("POST", "/api/fields", b).0, 422); }
    // a choice taken off the list stays where it was made, and is not offered to others
    let a = l.book(json!({ "titolo": "A", "campi": { &one: "Rovinato" } }));
    l.put(&format!("/api/fields/{one}"), json!({ "scelte": ["Buono"] }));
    l.put(&format!("/api/books/{a}"), json!({ "titolo": "A2", "campi": { &one: "Rovinato" } }));
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "B", "campi": { &one: "Rovinato" } })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/fields/{one}"), json!({ "tipo": "numero" })).0, 409);
    l.put(&format!("/api/fields/{n}"), json!({ "tipo": "testo" }));
    l.put("/api/fields/order", json!({ "ids": [one.parse::<i64>().unwrap(), n.parse::<i64>().unwrap()] }));
    assert_eq!(l.get("/api/fields")["items"][0]["nome"], "Dorso");
    l.del(&format!("/api/fields/{one}"));
    assert_eq!(l.get(&format!("/api/books/{a}"))["campi"], json!({}));
}

#[test]
fn tags_are_put_on_many_merged_and_counted() {
    let l = lib();
    let b: Vec<i64> = ["A", "B", "C"].iter().map(|t| l.book(json!({ "titolo": t, "parole_chiave": "mare" }))).collect();
    let red = l.post("/api/tags", json!({ "nome": "Da vendere", "colore": "rosso" }))["id"].as_i64().unwrap();
    let v = l.post("/api/books/bulk", json!({ "ids": [b[0], b[1]], "aggiungi_tag": [red, "Vacanze"] }));
    assert_eq!(v["fatti"], 2, "{v}");
    let names = |i: i64| l.get(&format!("/api/books/{i}"))["tag"].as_array().unwrap().iter().map(|t| t["nome"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((names(b[0]), names(b[2])), (vec!["Da vendere".to_string(), "Vacanze".into()], vec![]));
    assert_eq!(l.get(&format!("/api/books/{}", b[0]))["parole_chiave"], "mare", "the keywords are another thing");
    // the same word with other capitals is the same tag
    l.put(&format!("/api/books/{}/tags", b[2]), json!({ "tag": ["VACANZE", "Regalo"] }));
    let all = l.get("/api/tags")["items"].clone();
    let of = |n: &str| all.as_array().unwrap().iter().find(|t| t["nome"] == n).unwrap().clone();
    assert_eq!((all.as_array().unwrap().len(), &of("Vacanze")["libri"], &of("Da vendere")["colore"]), (3, &json!(3), &json!("rosso")));
    assert_eq!(l.get(&format!("/api/books?tag={red}"))["total"], 2);
    assert_eq!(l.titles("/api/books?q=regalo"), ["C"]);
    assert_eq!(l.get("/api/overview/tag")["items"][0]["n"], 3);
    l.post("/api/books/bulk", json!({ "ids": [b[1]], "togli_tag": [red] }));
    assert_eq!(names(b[1]), ["Vacanze"]);
    // one of two: the item that had both has it once
    l.post("/api/tags/merge", json!({ "tieni": red, "altri": [of("Vacanze")["id"]] }));
    for i in &b { assert_eq!(names(*i).iter().filter(|n| *n == "Da vendere").count(), 1); }
    assert_eq!(l.no("POST", "/api/tags/merge", json!({ "tieni": red, "altri": [red] })).0, 422);
    for x in [json!({ "nome": "a;b" }), json!({ "nome": " " }), json!({ "nome": "Z", "colore": "red;}" })] { assert_eq!(l.no("POST", "/api/tags", x).0, 422); }
    assert_eq!(l.no("POST", "/api/tags", json!({ "nome": "REGALO" })).0, 409);
    l.put(&format!("/api/tags/{red}"), json!({ "nome": "Venduti" }));
    l.del(&format!("/api/tags/{red}"));
    assert_eq!((names(b[0]).len(), l.get("/api/books")["total"].clone()), (0, json!(3)));
}

#[test]
fn fields_and_tags_go_out_and_come_back() {
    let l = lib();
    let n = field(&l, json!({ "nome": "Spessore", "tipo": "numero" }));
    let d = field(&l, json!({ "nome": "Restaurato il", "tipo": "data" }));
    l.book(json!({ "titolo": "A", "tag": ["Vacanze", "Da vendere"], "campi": { &n: 9.5, &d: "2026-03-01" }, "autori": [{ "nome": "Anna Rossi" }] }));
    let csv = l.file("/api/export?formato=completo");
    assert!(String::from_utf8_lossy(&csv).lines().next().unwrap().ends_with("Spessore;Restaurato il"));
    let new = lib();
    field(&new, json!({ "nome": "Altro campo", "tipo": "testo" }));
    let n2 = field(&new, json!({ "nome": "SPESSORE", "tipo": "numero" }));
    new.book(json!({ "titolo": "A", "tag": ["Mio"], "autori": [{ "nome": "Anna Rossi" }] }));
    let (_, dry) = new.send("/api/import", &csv);
    assert_eq!((&dry["aggiornati"], &dry["cambi"]["tag"], &dry["cambi"]["campi"]), (&json!(1), &json!(1), &json!(1)), "{dry}");
    assert_eq!(new.get("/api/tags")["items"].as_array().unwrap().len(), 1, "a trial leaves nothing");
    // what is not wanted is not touched
    new.send("/api/import?esegui=1&campi=titolo", &csv);
    assert_eq!(new.get("/api/books/1")["campi"], json!({}));
    new.send("/api/import?esegui=1", &csv);
    let b = new.get("/api/books/1");
    assert_eq!((&b["campi"], b["tag"].as_array().unwrap().len()), (&json!({ n2: 9.5 }), 3), "{b}");
    // a cell that the field does not take stops that row, and says which
    let (_, v) = new.send("/api/import", "titolo;Spessore\nB;tanto\nC;3\n".as_bytes());
    assert_eq!((&v["nuovi"], v["errori"].as_array().unwrap().len(), &v["errori"][0]["titolo"]), (&json!(1), 1, &json!("B")), "{v}");
}

#[test]
fn a_file_of_any_kind_is_kept_with_its_item() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    let p = format!("/api/books/{b}/attachments");
    let (s, a) = l.send(&format!("{p}?nome=C:%5Cgiu%5CScontrino.PDF"), b"%PDF-1.4 ciao");
    assert!(code(s) && a["nome"] == "Scontrino.PDF" && a["apribile"] == true && a["dimensione"] == 13, "{a}");
    let (_, x) = l.send(&format!("{p}?nome=../../regalo.exe"), b"MZ qualunque cosa");
    assert_eq!((&x["nome"], &x["apribile"]), (&json!("regalo.exe"), &json!(false)), "a program is kept, never opened");
    for n in ["a.command", "a.html", "a.svg", "a.bat", "a.docm", "senza", "a.pdf.app"] { assert!(!pinakes_core::attachments::opens(n), "{n}"); }
    // on the disk its name says nothing, and stands in the folder of the library
    let f = x["file"].as_str().unwrap();
    assert!(f.ends_with(".dat") && l.1.join("copertine").join(f).is_file());
    assert_eq!(l.file(&format!("/api/attachments/{}", x["id"])), b"MZ qualunque cosa");
    // a new name keeps the end that says what it is
    l.put(&format!("/api/attachments/{}", x["id"]), json!({ "nome": "innocuo.pdf" }));
    assert_eq!(l.get(&format!("/api/books/{b}"))["documenti"][1]["nome"], "innocuo.pdf.exe");
    assert_eq!(l.no("PUT", &format!("/api/attachments/{}", x["id"]), json!({ "nome": " " })).0, 422);
    assert_eq!(l.send(&p, b"").0, 422);
    assert_eq!(l.send("/api/books/99/attachments", b"x").0, 404);
    assert_eq!(l.send(&p, &vec![0; 100 * 1024 * 1024 + 1]).0, 413);
    l.del(&format!("/api/attachments/{}", x["id"]));
    assert!(!l.1.join("copertine").join(f).exists());
    for _ in 0..99 { assert!(code(l.send(&p, b"x").0)); }
    let files = || std::fs::read_dir(l.1.join("copertine")).unwrap().count();
    let n = files();
    assert_eq!((l.send(&p, b"x").0, files()), (409, n), "one too many leaves nothing on the disk");
}

#[test]
fn attachments_are_in_the_copy_and_go_with_the_item() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    let a = l.send(&format!("/api/books/{b}/attachments?nome=note.bin"), b"qualunque cosa").1;
    let zip = l.file("/api/backup");
    let new = lib();
    assert_eq!(new.send("/api/restore", &zip).0, 200);
    assert_eq!(new.file(&format!("/api/attachments/{}", a["id"])), b"qualunque cosa");
    // a file made by others cannot make this one read outside its folder
    {
        let c = Connection::open(new.1.join("biblioteca.db")).unwrap();
        c.execute("UPDATE allegati SET file = '../biblioteca.db'", []).unwrap();
    }
    assert_eq!(new.no("GET", &format!("/api/attachments/{}", a["id"]), Value::Null).0, 404);
    let bad = new.file("/api/backup");
    let third = lib();
    assert_eq!(third.send("/api/restore", &bad).0, 200);
    assert_eq!(third.get("/api/books/1")["documenti"], json!([]));
    // from the bin it comes back whole; taken off, its file goes too
    let f = l.1.join("copertine").join(a["file"].as_str().unwrap());
    l.del(&format!("/api/books/{b}"));
    assert_eq!(l.post(&format!("/api/books/{b}/restore"), Value::Null)["documenti"][0]["nome"], "note.bin");
    l.del(&format!("/api/attachments/{}", a["id"]));
    assert!(!f.exists());
}

#[test]
fn two_items_made_one_keep_what_was_on_both() {
    let l = lib();
    let (x, y) = (field(&l, json!({ "nome": "X", "tipo": "testo" })), field(&l, json!({ "nome": "Y", "tipo": "testo" })));
    let a = l.book(json!({ "titolo": "A", "tag": ["Uno"], "campi": { &x: "mio" } }));
    let b = l.book(json!({ "titolo": "A", "tag": ["Uno", "Due"], "campi": { &x: "tuo", &y: "in più" }, "personaggi": "Marko" }));
    l.send(&format!("/api/books/{b}/attachments?nome=a.txt"), b"ciao");
    let v = l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!((v["tag"].as_array().unwrap().len(), &v["campi"], &v["documenti"][0]["nome"], &v["personaggi"]), (2, &json!({ x: "mio", y: "in più" }), &json!("a.txt"), &json!("Marko")));
}

#[test]
fn a_page_of_the_network_is_not_told_what_is_private() {
    // what `home` adds to the questions of who only looks
    let l = lib();
    let f = field(&l, json!({ "nome": "Pagato", "tipo": "testo" }));
    l.book(json!({ "titolo": "A", "tag": ["Segreto"], "campi": { &f: "tantissimo" } }));
    let n = |q: String| match l.0.handle(Req::new("GET", &format!("/api/books?pubblici=1{q}"), vec![])) { Reply::Json(_, v) => v["total"].as_i64().unwrap(), _ => panic!() };
    assert_eq!((n(String::new()), n("&q=segreto".into()), n("&q=tantissimo".into()), n("&q=%22segreto%22".into())), (1, 0, 0, 0));
    assert_eq!((n("&tag=99".into()), n(format!("&campo_{f}=niente"))), (1, 1), "nor can it ask, and read the answer in how many there are");
}

#[test]
fn a_name_that_looks_like_a_formula_is_text_in_a_spreadsheet() {
    let l = lib();
    let names = ["=1+1", "@x", "-meno", "+più", "Spessore"];
    let ids: Vec<String> = names.iter().map(|n| field(&l, json!({ "nome": n, "tipo": "testo" }))).collect();
    let k = l.post("/api/types", json!({ "nome": "=Tipo()" }))["codice"].clone();
    l.book(json!({ "titolo": "A", "tipo_media": k, "tag": ["=Tag()"], "campi": ids.iter().map(|i| (i.clone(), json!(format!("=v{i}")))).collect::<serde_json::Map<_, _>>() }));
    let csv = l.file("/api/export?formato=completo");
    let text = String::from_utf8(csv.clone()).unwrap();
    let head: Vec<&str> = text.trim_start_matches('\u{feff}').lines().next().unwrap().split(';').collect();
    assert_eq!(head[head.len() - 5..], ["'=1+1", "'@x", "'-meno", "'+più", "Spessore"]);
    assert!(head[..head.len() - 5].iter().all(|h| !h.starts_with('\'')), "the columns of the program are as they were: {head:?}");
    assert!(text.lines().flat_map(|r| r.split(';')).all(|c| !c.starts_with(['=', '@'])), "{text}");
    // what was written is read back, in the field it came from
    let new = lib();
    let back: Vec<String> = names.iter().rev().map(|n| field(&new, json!({ "nome": n, "tipo": "testo" }))).collect();
    new.post("/api/types", json!({ "nome": "=Tipo()" }));
    let (_, v) = new.send("/api/import?esegui=1", &csv);
    assert_eq!((&v["nuovi"], &v["tipi_ignoti"]), (&json!(1), &json!([])), "{v}");
    let b = new.get("/api/books/1");
    let want: serde_json::Map<_, _> = back.iter().rev().zip(&ids).map(|(to, from)| (to.clone(), json!(format!("=v{from}")))).collect();
    assert_eq!((&b["campi"], &b["tag"][0]["nome"], &b["tipo_media"]), (&json!(want), &json!("=Tag()"), &k), "{b}");
    // a header somebody wrote by hand, without the apostrophe, is the same field
    let (_, v) = new.send("/api/import?esegui=1", "titolo;=1+1\nB;ciao\n".as_bytes());
    assert_eq!(v["nuovi"], 1, "{v}");
    assert_eq!(new.get("/api/books/2")["campi"], json!({ &back[4]: "ciao" }));
}

#[test]
fn a_tag_is_found_by_a_piece_of_its_name_and_by_its_number() {
    let l = lib();
    let id = l.post("/api/tags", json!({ "nome": "Perché no", "colore": "blu" }))["id"].clone();
    l.post("/api/tags", json!({ "nome": "Estate" }));
    let found = l.get("/api/tags?q=perche");
    assert_eq!((found["items"].as_array().unwrap().len(), &found["items"][0]["id"]), (1, &id));
    assert_eq!(l.get(&format!("/api/tags/{id}"))["nome"], "Perché no");
    assert_eq!(l.no("GET", "/api/tags/99", serde_json::Value::Null).0, 404);
}
