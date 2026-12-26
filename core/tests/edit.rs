//! Correcting a book: nothing is written until it holds together, and what was there can come back.
mod common;
use common::*;
use serde_json::{json, Value};

const ONE: &str = "OEBPS/testo/uno.xhtml";
fn book(l: &Lib) -> (i64, String) { let b = l.post("/api/digital/new", json!({ "percorso": fixtures().join("pinocchio.epub") })); let f = b["digitali"][0]["id"].as_i64().unwrap(); (f, format!("/api/digital/{f}")) }
fn text(l: &Lib, u: &str, p: &str) -> String { l.get(&format!("{u}/source?p={p}"))["testo"].as_str().unwrap().into() }

#[test]
fn words_are_corrected_and_the_marks_follow() {
    let l = lib();
    let (_, u) = book(&l);
    let s = l.get(&format!("{u}/source"));
    // the book of the tests has one of its own: its contents look for the style in the wrong place
    let own = json!([{ "percorso": "OEBPS/nav.xhtml", "cosa": "manca", "che": "../stile.css" }]);
    assert_eq!((&s["problemi"], &s["parti"][0]["percorso"], &s["parti"][0]["capitolo"]), (&own, &json!(ONE), &json!(true)), "{s}");
    let was = text(&l, &u, ONE);
    // a highlight near the end of the chapter
    let hit = l.get(&format!("{u}/find?q=pezzo%20di%20legno"))["items"][0].clone();
    let m = l.post(&format!("{u}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": hit["parte"], "da": hit["da"], "a": hit["a"] }, "testo": hit["trovato"] }))["segni"][0].clone();
    let now = was.replacen("<p", "<p>Una frase nuova in cima.</p><p", 1);
    let part = |t: &str| json!({ ONE: t });
    // seen first, and nothing is written
    let v = l.post(&format!("{u}/preview"), json!({ "percorso": ONE, "parti": part(&now) }));
    assert!(v["html"].as_str().unwrap().contains("Una frase nuova in cima."));
    assert_eq!(text(&l, &u, ONE), was);
    let v = l.post(&format!("{u}/source"), json!({ "impronta": s["impronta"], "parti": part(&now) }));
    assert_eq!((&v["problemi"], v["impronta"] != s["impronta"]), (&own, true));
    assert_eq!(text(&l, &u, ONE), now);
    let after = l.get(&format!("{u}/marks"))["segni"][0].clone();
    let again = l.get(&format!("{u}/find?q=pezzo%20di%20legno"))["items"][0].clone();
    assert!(after["punto"]["da"] == again["da"] && after["punto"]["da"] != m["punto"]["da"], "{after} {again}");
    // somebody with the old page open does not write over it
    assert_eq!(l.no("POST", &format!("{u}/source"), json!({ "impronta": s["impronta"], "parti": part(&was) })).0, 409);
    l.post(&format!("{u}/original"), Value::Null);
    assert_eq!(text(&l, &u, ONE), was);
}

#[test]
fn what_does_not_hold_is_said_and_not_written() {
    let l = lib();
    let (_, u) = book(&l);
    let (s, was) = (l.get(&format!("{u}/source")), text(&l, &u, ONE));
    let torn = was.replacen("</p>", "", 1);
    let r = l.call("POST", &format!("{u}/source"), json!({ "impronta": s["impronta"], "parti": { ONE: torn } }));
    assert_eq!((r.0, &r.1["data"]["percorso"]), (422, &json!(ONE)), "{r:?}");
    assert!(r.1["data"]["problema"]["riga"].as_i64().unwrap() > 1);
    let css = s["parti"].as_array().unwrap().iter().find(|x| x["tipo"] == "stile").unwrap()["percorso"].as_str().unwrap().to_string();
    let bad = was.replacen("<p", "<p><a href=\"nessuno.xhtml\">x</a><img src=\"../img/manca.png\" alt=\"\"/><a href=\"#nulla\">y</a></p><p", 1);
    let v = l.post(&format!("{u}/check"), json!({ "parti": { ONE: bad, css.as_str(): "p { color: red" } }))["problemi"].clone();
    let all: Vec<(&str, &str)> = v.as_array().unwrap().iter().map(|x| (x["cosa"].as_str().unwrap(), x["che"].as_str().unwrap())).collect();
    for want in [("manca", "nessuno.xhtml"), ("manca", "../img/manca.png"), ("ancora", "#nulla"), ("graffe", "")] { assert!(all.contains(&want), "{want:?} {all:?}"); }
    // only the words of the book, and nothing out of it
    for p in ["../fuori.xhtml", "META-INF/container.xml", "OEBPS/content.opf", "OEBPS/img/legno.png", "nuovo.xhtml"] {
        assert_eq!(l.no("POST", &format!("{u}/source"), json!({ "impronta": s["impronta"], "parti": { p: "x" } })).0, 404, "{p}");
        assert_eq!(l.no("GET", &format!("{u}/source?p={p}"), Value::Null).0, 404);
    }
    // what is seen before writing is as harmless as what is read
    let evil = was.replacen("<p", "<script>alert(1)</script><p onclick=\"x()\">qui</p><img src=\"https://fuori.example/x.png\"/><p", 1);
    let h = l.post(&format!("{u}/preview"), json!({ "percorso": ONE, "parti": { ONE: evil } }))["html"].as_str().unwrap().to_string();
    assert!(h.contains("qui") && !["script", "onclick", "fuori.example"].iter().any(|w| h.contains(w)), "{h}");
}

#[test]
fn the_contents_are_written_in_both_places() {
    let l = lib();
    let (_, u) = book(&l);
    let s = l.get(&format!("{u}/source"));
    let list = json!([{ "titolo": "Prima parte", "percorso": "", "livello": 0 }, { "titolo": "Uno & \"due\"", "percorso": ONE, "ancora": "", "livello": 1 }, { "titolo": "Tre", "percorso": "OEBPS/testo/tre.xhtml", "ancora": "fine", "livello": 5 }, { "titolo": "Due", "percorso": "OEBPS/testo/due.xhtml", "livello": 0 }]);
    let v = l.post(&format!("{u}/source"), json!({ "impronta": s["impronta"], "indice": list }));
    let said = |v: &Value| v["indice"].as_array().unwrap().iter().map(|x| (x["titolo"].as_str().unwrap().to_string(), x["livello"].as_i64().unwrap(), x["percorso"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(said(&v), [("Prima parte".to_string(), 0, String::new()), ("Uno & \"due\"".into(), 1, ONE.into()), ("Tre".into(), 2, "OEBPS/testo/tre.xhtml".into()), ("Due".into(), 0, "OEBPS/testo/due.xhtml".into())]);
    // who reads it sees the ones that lead somewhere
    assert_eq!(l.get(&format!("{u}/book"))["indice"].as_array().unwrap().len(), 3);
    // the older contents say the same: read as they stand in the file
    let c = l.0.db();
    let p: String = c.query_row("SELECT posto FROM digitali", [], |r| r.get(0)).unwrap();
    drop(c);
    let mut z = zip::ZipArchive::new(std::fs::File::open(l.1.join("digitali").join(p)).unwrap()).unwrap();
    let n = z.file_names().map(|n| n.unwrap().to_string()).find(|n| n.ends_with(".ncx")).unwrap();
    let mut x = String::new();
    std::io::Read::read_to_string(&mut z.by_name(&n).unwrap(), &mut x).unwrap();
    assert!(x.contains("Uno &amp; \"due\"") && x.contains("src=\"testo/tre.xhtml#fine\"") && x.contains("playOrder=\"4\""), "{x}");
    for bad in [json!([{ "titolo": "", "percorso": ONE }]), json!([{ "titolo": "x", "percorso": "../fuori" }])] { assert_eq!(l.no("POST", &format!("{u}/source"), json!({ "impronta": v["impronta"], "indice": bad })).0, 422); }
}

#[test]
fn a_copy_that_cannot_be_read_does_not_make_a_change_a_failure() {
    let l = lib();
    let (_, u) = book(&l);
    std::fs::create_dir_all(l.1.join("copie")).unwrap();
    std::fs::write(l.1.join("copie/20200101-100000-giorno.db"), b"niente").unwrap();
    assert!(l.get("/api/copies")["items"].as_array().unwrap().iter().any(|c| c["nome"] == "20200101-100000-giorno.db"), "{}", l.get("/api/copies"));
    let (s, t) = (l.get(&format!("{u}/source")), text(&l, &u, ONE));
    let v = l.post(&format!("{u}/source"), json!({ "impronta": s["impronta"], "parti": { ONE: t.replacen("<p", "<p>Nuovo.</p><p", 1) } }));
    assert_ne!(v["impronta"], s["impronta"]);
}
