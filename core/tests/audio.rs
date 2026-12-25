//! Recordings: what they say of themselves, and listening to them.
mod common;
use common::*;
use serde_json::{json, Value};

#[test]
fn a_recording_says_who_and_how_long() {
    let l = lib();
    for (n, kind, chapters) in [("zeno.m4b", "m4b", 3), ("zeno.mp3", "mp3", 3), ("zeno.ogg", "ogg", 3), ("zeno.flac", "flac", 0)] {
        let p = l.post("/api/digital/read", json!({ "percorso": fixtures().join(n) }));
        let b = &p["libro"];
        assert_eq!((p["formato"].as_str(), b["titolo"].as_str(), b["tipo_media"].as_str()), (Some(kind), Some("La coscienza di Zeno"), Some("audiolibro")), "{n}: {p}");
        assert_eq!(b["autori"][0]["nome"], "Italo Svevo", "{n}");
        assert_eq!((&b["interpreti"], &b["anno_pubblicazione"]), (&json!("Ada Neri"), &json!(1923)), "{n}: {b}");
        let secs = p["durata"].as_i64().unwrap();
        assert!(if n == "zeno.flac" { secs == 10 } else { (69..=72).contains(&secs) }, "{n}: {secs}");
        assert_eq!(p["anteprima"].is_string(), chapters == 3 && n != "zeno.ogg", "{n}");
        let id = l.post("/api/digital/new", json!({ "percorso": fixtures().join(n) }))["digitali"][0]["id"].clone();
        let c = l.get(&format!("/api/digital/{id}/chapters"))["items"].clone();
        assert_eq!(c.as_array().unwrap().len(), chapters, "{n}: {c}");
        if chapters > 0 { assert_eq!((&c[1]["titolo"], c[1]["da"].as_f64().unwrap().round() as i64), (&json!("Il fumo"), 20), "{n}"); }
    }
}

#[test]
fn a_spoiled_recording_is_only_a_name() {
    let l = lib();
    for n in ["zeno.m4b", "zeno.mp3", "zeno.ogg", "zeno.flac"] {
        let b = std::fs::read(fixtures().join(n)).unwrap();
        for cut in [40, 200, 1000, b.len() / 2] {
            let mut x = b[..cut].to_vec();
            // numbers as large as they can be, where sizes are written
            for i in (30..cut.min(4000)).step_by(37) { x[i] = 0xff; }
            let p = l.1.join(format!("rotto-{cut}-{n}"));
            std::fs::write(&p, &x).unwrap();
            let r = l.post("/api/digital/read", json!({ "percorso": p }));
            assert!(r["libro"]["titolo"].as_str().is_some_and(|t| !t.is_empty()), "{n} {cut}");
        }
    }
}

#[test]
fn a_recording_in_more_files_is_one() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Zeno", "tipo_media": "audiolibro" }));
    let add = |n: &str, nome: &str| { let f = l.post("/api/digital", json!({ "libro_id": b, "percorso": fixtures().join(n) })); l.put(&format!("/api/digital/{}", f["id"]), json!({ "nome": nome })); format!("/api/digital/{}", f["id"]) };
    let (one, two) = (add("zeno.mp3", "Capitolo 1"), add("zeno.ogg", "Capitolo 2"));
    let item = || l.get(&format!("/api/books/{b}"));
    assert_eq!((&item()["durata_minuti"], &item()["avanzamento_in"]), (&json!(2), &json!("minuti")));
    let hear = |f: &str, s: i64, secs: i64| l.put(&format!("{f}/place"), json!({ "punto": { "secondo": s }, "fatto": s as f64 / 70.0, "secondi": secs }));
    hear(&one, 65, 65);
    assert_eq!((&item()["stato_lettura"], &item()["pagina_corrente"]), (&json!("in_lettura"), &json!(1)));
    hear(&two, 30, 30);
    assert_eq!(item()["pagina_corrente"], 1);
    // a jump to the end is not the end
    hear(&two, 0, 0); hear(&two, 71, 1);
    assert_eq!(item()["stato_lettura"], "in_lettura");
    hear(&two, 50, 20); hear(&two, 71, 21);
    assert_eq!((&item()["stato_lettura"], &item()["pagina_corrente"]), (&json!("letto"), &json!(2)));
    let sit = l.get(&format!("/api/books/{b}/diary"))["sedute"].as_array().unwrap().iter().filter_map(|s| s["minuti"].as_i64()).sum::<i64>();
    assert_eq!(sit, 2, "the minutes heard");
    // a duration somebody wrote is not changed
    l.put(&format!("/api/books/{b}"), json!({ "durata_minuti": 500 }));
    add("zeno.flac", "Capitolo 3");
    assert_eq!(item()["durata_minuti"], 500);
    assert_eq!(l.no("GET", &format!("{two}/book"), Value::Null).0, 422);
}
