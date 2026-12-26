//! One Markdown file for each item, in a folder where somebody else writes too.
mod common;
use common::*;
use pinakes_core::markdown::safe;
use serde_json::{json, Value};
use std::path::Path;

fn read(p: &Path) -> String { std::fs::read_to_string(p).unwrap() }
fn list(d: &Path) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }
fn go(l: &Lib, d: &Path) -> Value { l.post("/api/export/markdown", json!({ "cartella": d })) }

#[test]
fn a_file_for_each_item_and_what_is_added_by_hand_stays() {
    let (l, t) = (lib(), tempfile::tempdir().unwrap());
    let d = t.path();
    let a = l.book(json!({ "titolo": "Il nome della rosa: \"romanzo\"", "autori": [{ "nome": "Umberto Eco" }, { "nome": "Anna Rossi", "ruolo": "traduttore" }], "editori": ["Bompiani"], "anno_pubblicazione": 1980, "isbn13": "9788845292613", "parole_chiave": "giallo, monaci",
        "descrizione": "Un <!-- pinakes:fine --> <script>x</script>", "private_comment": "Regalo", "rating": 5, "stato_lettura": "letto" }));
    let b = l.book(json!({ "titolo": "Baudolino", "autori": [{ "nome": "Umberto Eco" }] }));
    l.book(json!({ "titolo": "Lo vorrei", "is_desiderata": 1 }));
    assert_eq!(l.send(&format!("/api/books/{a}/cover"), PNG).0, 200);
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Stat rosa\npristina nomine", "citazione": 1, "pagina": "503" }));
    l.post(&format!("/api/books/{a}/notes"), json!({ "testo": "Da rileggere" }));
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2020-01-01", "fine": "2020-02-01", "voto": 3.5 }));
    assert_eq!(go(&l, d)["nuovi"], 2);
    assert_eq!(list(d), ["Baudolino - Umberto Eco.md", "Il nome della rosa romanzo - Umberto Eco.md", &format!("pinakes-{a}.png")]);
    let rose = d.join("Il nome della rosa romanzo - Umberto Eco.md");
    let s = read(&rose);
    for x in ["titolo: \"Il nome della rosa: \\\"romanzo\\\"\"\n", "autori: [\"Umberto Eco\"]\n", "traduttori: [\"Anna Rossi\"]\n", "anno: 1980\n", "isbn: \"9788845292613\"\n", "parole_chiave: [\"giallo\",\"monaci\"]\n", "voto: 3.5\n", &format!("copertina: \"pinakes-{a}.png\"\n"),
        &format!("![](pinakes-{a}.png)"), "> Stat rosa\n> pristina nomine\n\n— pagina 503", "Da rileggere", "01/01/2020 – 01/02/2020, 3.5/5", "Regalo"] { assert!(s.contains(x), "{x}\n{s}"); }
    assert!(s.starts_with("---\npinakes: \"") && s.matches("<!-- pinakes:fine -->").count() == 1 && !s.contains("<script"));
    assert_eq!(std::fs::read(d.join(format!("pinakes-{a}.png"))).unwrap(), PNG);
    assert_eq!(l.get("/api/settings")["cartella_note"].as_str().map(Path::new), Some(pinakes_core::digital::real(d).unwrap().as_path()));
    // nothing has changed: nothing is written
    assert_eq!(go(&l, d)["uguali"], 2);

    // a person renames the file, moves it, writes in the header, above and below the marked part, and inside it
    std::fs::create_dir(d.join("Letti")).unwrap();
    let moved = d.join("Letti").join("La mia rosa.md");
    std::fs::rename(&rose, &moved).unwrap();
    let s = s.replacen("---\n", "---\ntags:\n  - medioevo\n- altro\n# mio\n", 1).replace("voto: 3.5\n", "voto: 3.5\nVisto con: \"Lia\"\nautori_miei:\n- Io\n").replace("<!-- pinakes:inizio", "Sopra, mio.\n\n<!-- pinakes:inizio").replace("Da rileggere", "Dentro, si perde") + "\nSotto, [[Baudolino]].\n";
    std::fs::write(&moved, &s).unwrap();
    l.put(&format!("/api/books/{a}"), json!({ "titolo": "La rosa", "rating": 3, "parole_chiave": "" }));
    let r = go(&l, d);
    assert_eq!((&r["nuovi"], &r["aggiornati"], &r["uguali"]), (&json!(0), &json!(1), &json!(1)));
    let s = read(&moved);
    for x in ["tags:\n  - medioevo\n- altro\n# mio\n", "Visto con: \"Lia\"\nautori_miei:\n- Io\n", "Sopra, mio.\n\n<!-- pinakes:inizio", "Da rileggere", "<!-- pinakes:fine -->\n\nSotto, [[Baudolino]].\n", "titolo: \"La rosa\"\n", "voto: 3\n", "# La rosa\n"] { assert!(s.contains(x), "{x}\n{s}"); }
    assert!(!s.contains("Dentro, si perde") && !s.contains("parole_chiave") && !s.contains("voto: 3.5") && s.matches("titolo:").count() == 1, "{s}");
    assert!(!rose.exists() && d.join("Letti").join(format!("pinakes-{a}.png")).exists());
    assert_eq!(go(&l, d)["uguali"], 2);

    // without the marks, the text is all theirs; lines may end as on Windows
    let bau = d.join("Baudolino - Umberto Eco.md");
    let own = format!("---\r\n{}\r\nmio: 1\r\n---\r\nSolo mio.\r\n", read(&bau).lines().nth(1).unwrap());
    std::fs::write(&bau, &own).unwrap();
    assert_eq!(go(&l, d)["senza_segni"], 1);
    let s = read(&bau);
    assert!(s.ends_with("mio: 1\r\n---\r\nSolo mio.\r\n") && s.contains("titolo: \"Baudolino\"\r\n") && !s.replace("\r\n", "").contains('\n'), "{s:?}");
    // an item that goes away does not take the notes of the person with it
    l.del(&format!("/api/books/{b}"));
    go(&l, d);
    assert!(bau.exists());
}

#[test]
fn files_of_others_are_not_touched() {
    let (l, t) = (lib(), tempfile::tempdir().unwrap());
    let d = t.path().join("note");
    std::fs::create_dir(&d).unwrap();
    std::fs::write(d.join("ALBUM.md"), "Il mio album").unwrap();
    std::fs::write(d.join("Con - Uno.md"), [0xff, 0xfe, 0x00]).unwrap();
    let ids: Vec<i64> = ["Album", "Album", "../fuori", "CON", "???"].iter().map(|x| l.book(json!({ "titolo": x }))).collect();
    assert_eq!(go(&l, &d)["nuovi"], 5);
    assert_eq!(list(&d), ["ALBUM.md", &format!("Album ({}).md", ids[0]), &format!("Album ({}).md", ids[1]), "Con - Uno.md", &format!("Libro {}.md", ids[4]), "_CON.md", "fuori.md"]);
    assert_eq!((read(&d.join("ALBUM.md")).as_str(), list(t.path())), ("Il mio album", vec!["note".to_string()]));
    assert_eq!(go(&l, &d)["uguali"], 5);
    // only the chosen ones
    let e = t.path().join("scelti");
    std::fs::create_dir(&e).unwrap();
    assert_eq!(l.post("/api/export/markdown", json!({ "cartella": e, "ids": [ids[3]] }))["nuovi"], 1);
    // a link does not lead out of the folder
    #[cfg(unix)] {
        let out = t.path().join("altrove.md");
        let s = read(&d.join("fuori.md"));
        std::fs::write(&out, &s).unwrap();
        std::fs::remove_file(d.join("fuori.md")).unwrap();
        std::os::unix::fs::symlink(&out, d.join("fuori.md")).unwrap();
        l.put(&format!("/api/books/{}", ids[2]), json!({ "titolo": "Cambiato" }));
        assert_eq!(go(&l, &d)["nuovi"], 1);
        assert_eq!(read(&out), s);
    }
    for bad in [json!(""), json!("note"), json!(d.join("manca")), json!(d.join("ALBUM.md")), json!(l.1), json!(l.1.join("copertine")), json!(5)] { assert_eq!(l.no("POST", "/api/export/markdown", json!({ "cartella": bad })).0, 422, "{bad}"); }
}

#[test]
fn names_are_good_on_every_system() {
    for (a, b) in [("a/b\\c:d*e?f\"g<h>i|j", "a b c d e f g h i j"), ("con.txt", "_con.txt"), ("Lpt1", "_Lpt1"), ("Com'è", "Com'è"), ("Fine...", "Fine"), (".nascosto", "nascosto"), ("a\tb\nc\0", "a b c"), ("Nota [1] #x", "Nota 1 x"), ("..", "")] { assert_eq!(safe(a), b); }
    assert!(safe(&"è".repeat(300)).len() <= 150);
}
