//! The library as pages for others: what is in them, what never is, and what happens to the folder.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn read(p: &Path) -> String { std::fs::read_to_string(p).unwrap() }
/// Every text in the folder, one after the other.
fn all(d: &Path) -> String {
    let mut s = String::new();
    for f in std::fs::read_dir(d).unwrap().flatten() { if f.path().is_dir() { s += &all(&f.path()); } else if f.path().extension().is_none_or(|e| e != "jpg") { s += &read(&f.path()); } }
    s
}
fn folder() -> (PathBuf, tempfile::TempDir) { let t = tempfile::tempdir().unwrap(); (t.path().to_path_buf(), t) }

#[test]
fn the_pages_show_the_library_and_nothing_private() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Camera segreta", "scaffale": "Alta", "mensola": "2" }))["id"].clone();
    let a = l.book(json!({ "titolo": "Dune </script><script>alert(1)</script>", "autori": [{ "nome": "Frank Herbert" }], "isbn13": "9788806219352", "descrizione": "Un pianeta <b>di</b> sabbia.", "prezzo": 77.5, "value": 88.5, "review": "Recensita",
        "private_comment": "Nota mia", "rating": 4, "posizione_id": shelf, "from_where": "Mercatino", "dedica": "A Lia", "proprietario": "Lia" }));
    l.book(json!({ "titolo": "Emma", "is_desiderata": 1 }));
    l.book(json!({ "titolo": "Fuori uno", "non_pubblicare": 1 }));
    let tagged = l.book(json!({ "titolo": "Fuori due" }));
    l.put(&format!("/api/books/{tagged}"), json!({ "tag": ["riservato"] }));
    let tag = l.get("/api/tags")["items"][0]["id"].clone();
    l.post("/api/loans", json!({ "libro_id": a, "persona": "Marta" }));
    assert_eq!(l.send(&format!("/api/books/{a}/cover"), PNG).0, 200);
    let (d, _t) = folder();
    let r = l.post("/api/site", json!({ "cartella": d, "tag": [tag], "testo": "Prima riga\n<i>Seconda</i>" }));
    assert_eq!((r["titoli"].as_i64(), r["tolti"].as_i64()), (Some(1), Some(0)));
    let s = all(&d);
    for w in ["Dune", "Frank Herbert", "9788806219352", "Un pianeta", "<p>Prima riga</p>", "noindex", "default-src 'none'"] { assert!(s.contains(w), "{w}"); }
    // the list for programs is JSON: nothing in it is a page
    let pages = read(&d.join("index.html")) + &read(&d.join(format!("schede/{a}.html")));
    for w in ["<script>alert", "<b>di", "<i>Seconda"] { assert!(!pages.contains(w), "{w}"); }
    for w in ["77.5", "88.5", "Recensita", "Nota mia", "Mercatino", "A Lia", "Marta", "Camera segreta", "Emma", "Fuori uno", "Fuori due", "riservato"] { assert!(!s.contains(w), "{w}"); }
    assert!(d.join(format!("copertine/{a}.jpg")).is_file() && read(&d.join("index.html")).contains(&format!("copertine/{a}.jpg")));
    // nothing is fetched from anywhere, and nobody is told who reads
    for w in ["http://", "https://", "url(", "@import"] { assert!(!s.contains(w), "{w}"); }
    // what may be asked for
    l.post("/api/site", json!({ "cartella": d, "tag": [tag], "posizioni": true, "desideri": true, "descrizioni": false, "copertine": false, "nascosta": false }));
    let s = all(&d);
    for w in ["Camera segreta", "Emma"] { assert!(s.contains(w), "{w}"); }
    for w in ["Un pianeta", "noindex"] { assert!(!s.contains(w), "{w}"); }
    assert!(!d.join(format!("copertine/{a}.jpg")).exists());
    let o = l.get("/api/site");
    assert_eq!((o["titoli"].as_i64(), o["totale"].as_i64(), o["esclusi"].as_i64(), &o["opzioni"]["posizioni"]), (Some(2), Some(4), Some(1), &json!(true)));
}

#[test]
fn a_folder_with_something_else_is_left_alone_and_one_made_here_is_kept_in_step() {
    let l = lib();
    let (d, _t) = folder();
    assert_eq!(l.no("POST", "/api/site", json!({ "cartella": d })).0, 422, "an empty library");
    let (a, b) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    std::fs::write(d.join("tesi.txt"), "mia").unwrap();
    assert_eq!(l.no("POST", "/api/site", json!({ "cartella": d })).0, 422);
    assert_eq!((read(&d.join("tesi.txt")).as_str(), std::fs::read_dir(&d).unwrap().count()), ("mia", 1));
    for bad in ["", "relativa", "/non/esiste"] { assert_eq!(l.no("POST", "/api/site", json!({ "cartella": bad })).0, 422, "{bad}"); }
    assert_eq!(l.no("POST", "/api/site", json!({ "cartella": l.1 })).0, 422, "the folder of the data");
    let d = d.join("sito");
    std::fs::create_dir(&d).unwrap();
    l.post("/api/site", json!({ "cartella": d }));
    // what the person put there afterwards stays; what is no longer shown goes; what is the same is not written again
    std::fs::write(d.join("CNAME"), "x").unwrap();
    std::fs::write(d.join("schede/appunti.html"), "x").unwrap();
    l.put(&format!("/api/books/{b}"), json!({ "non_pubblicare": 1 }));
    let r = l.post("/api/site", json!({ "cartella": d }));
    assert_eq!((r["tolti"].as_i64(), r["nuovi"].as_i64(), r["uguali"].as_i64()), (Some(1), Some(0), Some(1)));
    assert!(d.join(format!("schede/{a}.html")).exists() && !d.join(format!("schede/{b}.html")).exists() && d.join("CNAME").exists() && d.join("schede/appunti.html").exists());
}

#[cfg(unix)]
#[test]
fn a_link_in_the_folder_leads_nowhere() {
    let l = lib();
    l.book(json!({ "titolo": "Uno" }));
    let (d, _t) = folder();
    let out = tempfile::tempdir().unwrap();
    std::fs::write(d.join("catalogo.json"), r#"{"formato":"pinakes-pagina"}"#).unwrap();
    std::os::unix::fs::symlink(out.path(), d.join("schede")).unwrap();
    assert_eq!(l.no("POST", "/api/site", json!({ "cartella": d })).0, 422);
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn what_stays_out_travels_with_the_item() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Uno", "non_pubblicare": 1 }));
    let b = l.book(json!({ "titolo": "Uno" }));
    l.post("/api/books/merge", json!({ "tieni": b, "altri": [a] }));
    let v: Value = l.get(&format!("/api/books/{b}"));
    assert_eq!(v["non_pubblicare"], 1, "joining two never puts in the open what was kept out");
}

fn shown(l: &Lib, d: &Path) -> String { l.post("/api/site", json!({ "cartella": d })); read(&d.join("index.html")) }

#[test]
fn a_tag_kept_out_is_still_out_when_it_is_joined_or_gone() {
    let l = lib();
    let (d, _t) = folder();
    let ids: Vec<i64> = ["Unito", "Eliminato", "Visibile"].iter().map(|t| l.book(json!({ "titolo": t }))).collect();
    for (i, t) in ids.iter().zip(["privato", "segreto", "altro"]) { l.put(&format!("/api/books/{i}/tags"), json!({ "tag": [t] })); }
    let tag = |n: &str| l.get("/api/tags")["items"].as_array().unwrap().iter().find(|t| t["nome"] == n).unwrap()["id"].clone();
    let (private, secret) = (tag("privato"), tag("segreto"));
    let s = l.put("/api/site", json!({ "tag": [private, secret] }));
    assert_eq!((s["titoli"].as_i64(), s["opzioni"]["tag"].as_array().map(Vec::len)), (Some(1), Some(2)));
    let kept = l.post("/api/tags", json!({ "nome": "nuovo" }))["id"].clone();
    l.post("/api/tags/merge", json!({ "tieni": kept, "altri": [private] }));
    l.del(&format!("/api/tags/{secret}"));
    let p = shown(&l, &d);
    assert!(p.contains("Visibile") && !p.contains("Unito") && !p.contains("Eliminato"), "{p}");
    assert_eq!(l.get("/api/site")["opzioni"]["tag"], json!([kept]));
}

#[test]
fn what_is_kept_from_somebody_at_home_is_not_shown_to_everybody() {
    let l = lib();
    let (d, _t) = folder();
    let (one, two) = (l.book(json!({ "titolo": "Nascosto" })), l.book(json!({ "titolo": "Per etichetta" })));
    l.book(json!({ "titolo": "Visibile" }));
    l.put(&format!("/api/books/{two}/tags"), json!({ "tag": ["adulti"] }));
    let tag = l.get("/api/tags")["items"][0]["id"].clone();
    let lia = l.post("/api/readers", json!({ "nome": "Lia", "livello": "guarda", "tag": [tag] }))["id"].clone();
    l.put(&format!("/api/books/{one}/hidden"), json!({ "lettori": [lia] }));
    let p = shown(&l, &d);
    assert!(p.contains("Visibile") && !p.contains("Nascosto") && !p.contains("Per etichetta"), "{p}");
    let s = l.get("/api/site");
    assert_eq!((s["titoli"].as_i64(), s["nascosti"].as_i64(), &s["opzioni"]["nascosti"]), (Some(1), Some(2), &json!(false)));
    // only when it is asked for
    l.put("/api/site", json!({ "nascosti": true }));
    assert_eq!(l.get("/api/site")["titoli"], 3);
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_page_is_replaced_and_what_it_led_to_is_untouched() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Uno" }));
    let (d, _t) = folder();
    let out = tempfile::tempdir().unwrap();
    l.post("/api/site", json!({ "cartella": d }));
    l.put(&format!("/api/books/{a}"), json!({ "titolo": "Due" }));
    for (n, f) in ["index.html".to_string(), "catalogo.json".into(), format!("schede/{a}.html")].iter().enumerate() {
        let to = out.path().join(n.to_string());
        std::fs::write(&to, if f == "catalogo.json" { r#"{"formato":"pinakes-pagina"}"# } else { "di un altro" }).unwrap();
        std::fs::remove_file(d.join(f)).unwrap();
        std::os::unix::fs::symlink(&to, d.join(f)).unwrap();
    }
    let (s, _) = l.call("POST", "/api/site", json!({ "cartella": d }));
    for n in 0..3 { assert!(!read(&out.path().join(n.to_string())).contains("Due"), "{n}"); }
    if s < 300 { for f in ["index.html", "catalogo.json"] { assert!(!std::fs::symlink_metadata(d.join(f)).unwrap().is_symlink() && read(&d.join(f)).contains("Due"), "{f}"); } }
    assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".tmp")));
}

#[test]
fn an_age_somebody_at_home_has_not_keeps_the_item_out_too() {
    let l = lib();
    let (d, _t) = folder();
    for (t, a) in [("Per adulti", json!("VM 18")), ("Non si capisce", json!("chissà")), ("Per tutti", json!("PER TUTTI")), ("Senza", Value::Null)] { l.book(json!({ "titolo": t, "classificazione_eta": a })); }
    assert_eq!(l.get("/api/site")["nascosti"], 0, "nobody at home has an age");
    let lia = l.post("/api/readers", json!({ "nome": "Lia", "livello": "guarda", "eta": 10 }))["id"].clone();
    let p = shown(&l, &d);
    assert!(p.contains("Per tutti") && p.contains("Senza") && !p.contains("Per adulti") && !p.contains("Non si capisce"), "{p}");
    // what the page leaves out is what that person does not see
    let ids: Vec<i64> = l.get("/api/books")["items"].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).collect();
    let unseen = ids.iter().filter(|i| l.get(&format!("/api/books/{i}/hidden"))["items"].as_array().unwrap().iter().any(|r| r["id"] == lia && (r["per_eta"] == 1 || r["eta_ignota"] == 1))).count();
    assert_eq!(l.get("/api/site")["nascosti"], unseen);
}
