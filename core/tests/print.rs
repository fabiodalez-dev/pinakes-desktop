//! A catalogue to read or print: as a page for a browser and as a PDF.
mod common;
use common::*;
use serde_json::json;

#[test]
fn a_page_says_what_there_is_and_nothing_private() {
    let l = lib();
    l.put("/api/settings", json!({ "nome": "Casa <b>mia</b>" }));
    let g = l.post("/api/genres", json!({ "nome": "Narrativa & co" }))["id"].clone();
    let a = l.book(json!({ "titolo": "<script>alert(1)</script>", "autori": [{ "nome": "Umberto \"Eco\"" }], "private_comment": "SEGRETO", "prezzo": 77.31, "genere_id": g }));
    let b = l.book(json!({ "titolo": "Baudolino", "autori": [{ "nome": "Umberto Eco" }] }));
    l.book(json!({ "titolo": "Lo vorrei", "is_desiderata": 1 }));
    l.post("/api/loans", json!({ "libro_id": a, "persona": "Marta", "data_prestito": "2025-01-01" }));
    assert_eq!(l.send(&format!("/api/books/{b}/cover"), PNG).0, 200);
    let page = |q: &str| String::from_utf8(l.file(&format!("/api/export/page?{q}"))).unwrap();
    let s = page("copertine=1&ordine=genere");
    assert!(s.contains("&lt;script&gt;") && !s.contains("<script") && s.contains("Casa &lt;b&gt;") && s.contains("Narrativa &amp; co") && s.contains("Senza genere"), "{s}");
    assert!(!s.contains("SEGRETO") && !s.contains("Marta") && !s.contains("77,31") && !s.contains("Lo vorrei"));
    assert_eq!(s.matches("src=\"data:image/jpeg;base64,").count(), 1);
    assert!(!page("").contains("<img") && page("con_desiderata=1").contains("Lo vorrei"));
    let one = page(&format!("ids={b}"));
    assert!(one.contains("Baudolino") && !one.contains("Narrativa") && one.contains("Titoli: 1"));
    // the words are in the language of the interface
    l.put("/api/settings", json!({ "lingua": "de" }));
    assert!(page("ordine=genere").contains("Ohne Genre"));
}

#[test]
fn a_pdf_is_made_also_with_covers_that_cannot_be_read() {
    let l = lib();
    assert_eq!(l.no("GET", "/api/export/pdf", json!(null)).0, 422);
    let a = l.book(json!({ "titolo": "Con copertina" }));
    let b = l.book(json!({ "titolo": "Copertina rotta" }));
    for i in [a, b] { assert_eq!(l.send(&format!("/api/books/{i}/cover"), PNG).0, 200); }
    let n = l.get(&format!("/api/books/{b}"))["copertina"].as_str().unwrap().to_string();
    std::fs::write(l.1.join("copertine").join(n), b"rotta").unwrap();
    let (with, none) = (l.file("/api/export/pdf?copertine=1"), l.file("/api/export/pdf"));
    assert!(with.starts_with(b"%PDF-") && none.starts_with(b"%PDF-") && with.windows(9).any(|w| w == b"DCTDecode") && !none.windows(9).any(|w| w == b"DCTDecode"));
    assert!(l.file("/api/export/pdf?cosa=inventario").starts_with(b"%PDF-"));
    assert_eq!(l.no("GET", "/api/export/pdf?ordine=boh", json!(null)).0, 422);
}
