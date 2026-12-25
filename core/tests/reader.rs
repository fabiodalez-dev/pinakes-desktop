//! Reading a digital book inside the program.
mod common;
use common::*;
use pinakes_core::{Reply, Req};
use serde_json::{json, Value};

/// An item with one of the fixtures: (item, file).
fn with(l: &Lib, n: &str, b: Value) -> (i64, String) {
    let b = l.book(b);
    let f = l.post("/api/digital", json!({ "libro_id": b, "percorso": fixtures().join(n) }));
    (b, format!("/api/digital/{}", f["id"]))
}
fn item(l: &Lib, b: i64) -> Value { l.get(&format!("/api/books/{b}")) }

#[test]
fn a_chapter_loses_what_could_do_harm() {
    let l = lib();
    let (_, f) = with(&l, "pinocchio.epub", json!({ "titolo": "Pinocchio" }));
    let b = l.get(&format!("{f}/book"));
    let n = b["parti"].as_array().unwrap().len();
    assert!(n >= 3 && b["indice"].as_array().unwrap().len() >= 3, "{b}");
    let mut words = String::new();
    for i in 0..n {
        let p = l.get(&format!("{f}/part/{i}"));
        let h = p["html"].as_str().unwrap().to_lowercase();
        for bad in ["<script", "onclick", "onload", "onerror", "<iframe", "<form", "<link", "<style", "javascript:", "http:", "https:", " href", "srcset"] { assert!(!h.contains(bad), "{i} {bad}: {h}"); }
        let css = p["css"].as_str().unwrap().to_lowercase();
        for bad in ["url(", "@import", "expression", "position", "<", "\\"] { assert!(!css.contains(bad), "{bad}: {css}"); }
        words += &h;
    }
    assert!(words.contains("pezzo di legno") && words.contains("src=\"libro-dentro:oebps%2fimg%2flegno.png\""), "{words}");
    assert_eq!(l.no("GET", &format!("{f}/part/{n}"), Value::Null).0, 404);
    // a link says where it goes, and the page decides
    let go: Vec<Value> = (0..n).flat_map(|i| l.get(&format!("{f}/part/{i}"))["vai"].as_array().unwrap().clone()).collect();
    assert!(go.iter().any(|g| g["parte"].is_i64() && g["ancora"] == "k-visita"), "{go:?}");
    assert!(go.iter().all(|g| g["parte"].is_i64() || g["fuori"].as_str().is_some_and(|u| u.starts_with("http"))), "{go:?}");
    // its pictures, and nothing else of what the archive holds
    let Reply::File { mime, .. } = l.0.handle(Req::new("GET", &format!("{f}/asset?p=OEBPS/img/legno.png"), vec![])) else { panic!() };
    assert_eq!(mime, "image/png");
    for p in ["OEBPS/content.opf", "../../biblioteca.db", "/etc/passwd", "", "META-INF/container.xml"] { assert_eq!(l.no("GET", &format!("{f}/asset?p={p}"), Value::Null).0, 404, "{p}"); }
}

#[test]
fn words_are_found_where_the_page_counts_them() {
    let l = lib();
    let (_, f) = with(&l, "pinocchio.epub", json!({ "titolo": "Pinocchio" }));
    let r = l.get(&format!("{f}/find?q=PEZZO%20di%20legno"));
    let hit = &r["items"][0];
    assert_eq!(hit["trovato"].as_str().unwrap().to_lowercase(), "pezzo di legno");
    // the place is the count of the letters that are not spaces, from the beginning of the chapter
    let html = l.get(&format!("{f}/part/{}", hit["parte"]))["html"].as_str().unwrap().to_string();
    let text: Vec<char> = pinakes_core::markup::parse(&html, true).text().chars().filter(|c| !c.is_whitespace()).collect();
    let (a, z) = (hit["da"].as_u64().unwrap() as usize, hit["a"].as_u64().unwrap() as usize);
    assert_eq!(text[a..z].iter().collect::<String>().to_lowercase(), "pezzodilegno");
    assert_eq!(l.no("GET", &format!("{f}/find?q=a"), Value::Null).0, 422);
    assert_eq!(l.get(&format!("{f}/find?q=supercalifragilistico"))["items"], json!([]));
    // in a PDF the place is that of the letters of the page
    let (_, p) = with(&l, "dante.pdf", json!({ "titolo": "Dante" }));
    let w = l.get(&format!("{p}/words/0"));
    let text: Vec<char> = w["testo"].as_str().unwrap().chars().collect();
    assert_eq!(text.len(), w["punti"].as_array().unwrap().len());
    let word: String = w["testo"].as_str().unwrap().split_whitespace().find(|x| x.len() > 4).unwrap().into();
    let q: String = url::form_urlencoded::byte_serialize(word.as_bytes()).collect();
    let hit = l.get(&format!("{p}/find?q={q}"))["items"][0].clone();
    assert_eq!(hit["parte"], 0);
    assert_eq!(text[hit["da"].as_u64().unwrap() as usize..hit["a"].as_u64().unwrap() as usize].iter().collect::<String>(), word);
}

#[test]
fn pages_are_pictures() {
    let l = lib();
    for (n, pages) in [("dante.pdf", 5), ("fumetto.cbz", 4)] {
        let (_, f) = with(&l, n, json!({ "titolo": n }));
        assert_eq!(l.get(&format!("{f}/book"))["pagine"], pages);
        assert!(image::load_from_memory(&l.file(&format!("{f}/page/{}?w=300", pages - 1))).is_ok());
        assert_eq!(l.no("GET", &format!("{f}/page/{pages}"), Value::Null).0, 404);
    }
    let (_, f) = with(&l, "pascal.mobi", json!({ "titolo": "Pascal" }));
    assert_eq!(l.no("GET", &format!("{f}/book"), Value::Null).0, 422, "said, not shown empty");
}

#[test]
fn reading_moves_the_bookmark_and_counts_the_minutes() {
    let l = lib();
    let (b, f) = with(&l, "pinocchio.epub", json!({ "titolo": "Pinocchio", "numero_pagine": 200 }));
    let put = |part: f64, secs: i64| l.put(&format!("{f}/place"), json!({ "punto": { "parte": 1, "da": 7, "altro": "x" }, "fatto": part, "secondi": secs }));
    put(0.1, 20);
    assert_eq!(item(&l, b)["stato_lettura"], "da_leggere", "a look inside is not reading");
    put(0.25, 9_999);
    let i = item(&l, b);
    assert_eq!((&i["stato_lettura"], &i["pagina_corrente"]), (&json!("in_lettura"), &json!(50)));
    let sit = |l: &Lib| l.get(&format!("/api/books/{b}/diary"))["sedute"].clone();
    assert_eq!(sit(&l)[0]["minuti"], 2, "a page left open counts two minutes at most");
    for _ in 0..6 { put(0.5, 30); }
    assert_eq!((sit(&l).as_array().unwrap().len(), sit(&l)[0]["minuti"].as_i64().unwrap()), (1, 5), "one sitting for the day");
    assert_eq!(l.get(&format!("{f}/marks"))["punto"], json!({ "parte": 1, "da": 7 }));
    // to the end in one jump, and to the end by reading
    put(1.0, 1);
    assert_eq!(item(&l, b)["stato_lettura"], "in_lettura");
    put(0.95, 1); put(1.0, 1);
    let i = item(&l, b);
    assert_eq!((&i["stato_lettura"], &i["pagina_corrente"]), (&json!("letto"), &json!(200)));
    // in a PDF the page is the page; with nothing to count it is a percentage
    let (b, f) = with(&l, "dante.pdf", json!({ "titolo": "Dante", "numero_pagine": 5, "stato_lettura": "in_lettura" }));
    l.put(&format!("{f}/place"), json!({ "punto": { "parte": 2 }, "fatto": 0.6, "secondi": 1 }));
    assert_eq!(item(&l, b)["pagina_corrente"], 3);
    let (b, f) = with(&l, "fumetto.cbz", json!({ "titolo": "Fumetto", "stato_lettura": "in_lettura" }));
    l.0.db().execute("UPDATE libri SET numero_pagine = NULL WHERE id = ?", [b]).unwrap();
    l.put(&format!("{f}/place"), json!({ "punto": { "parte": 1 }, "fatto": 0.5, "secondi": 1 }));
    let i = item(&l, b);
    assert_eq!((&i["avanzamento_in"], &i["pagina_corrente"]), (&json!("percento"), &json!(50)));
    // while the timer goes the minutes are its own
    l.post("/api/timer", json!({ "azione": "avvia", "libro_id": b }));
    l.put(&format!("{f}/place"), json!({ "punto": { "parte": 2 }, "fatto": 0.75, "secondi": 120 }));
    assert_eq!(l.get(&format!("/api/books/{b}/diary"))["sedute"], json!([]));
    assert_eq!(item(&l, b)["pagina_corrente"], 75);
}

#[test]
fn what_is_highlighted_is_a_quotation_of_the_diary() {
    let l = lib();
    let (b, f) = with(&l, "dante.pdf", json!({ "titolo": "Dante" }));
    let notes = || l.get(&format!("/api/books/{b}/diary"))["appunti"].as_array().unwrap().clone();
    let r = l.post(&format!("{f}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": 1, "da": 3, "a": 20 }, "testo": "Nel mezzo del cammin", "colore": "verde", "nota": "L’inizio." }));
    let m = &r["segni"][0];
    assert_eq!((&m["colore"], &m["nota"], &m["punto"]["da"]), (&json!("verde"), &json!("L’inizio."), &json!(3)));
    let q = notes().into_iter().find(|n| n["citazione"] == 1).unwrap();
    assert_eq!((&q["testo"], &q["pagina"], &q["segno_id"]), (&json!("Nel mezzo del cammin"), &json!("2"), &m["id"]));
    assert_eq!(notes().len(), 2);
    // corrected in the diary, it is corrected in the book
    l.put(&format!("/api/notes/{}", q["id"]), json!({ "testo": "Nel mezzo del cammin di nostra vita" }));
    let at = format!("{f}/marks/{}", m["id"]);
    let s = l.put(&at, json!({ "colore": "rosa", "nota": "" }))["segni"][0].clone();
    assert_eq!((&s["testo"], &s["colore"], &s["nota"]), (&json!("Nel mezzo del cammin di nostra vita"), &json!("rosa"), &Value::Null));
    assert_eq!(notes().len(), 1);
    // bookmarks are not quotations
    l.post(&format!("{f}/marks"), json!({ "tipo": "segnalibro", "punto": { "parte": 0 }, "testo": "" }));
    assert_eq!(notes().len(), 1);
    // taken away from one side it goes from the other
    l.del(&format!("/api/notes/{}", q["id"]));
    assert_eq!(l.get(&format!("{f}/marks"))["segni"].as_array().unwrap().len(), 1);
    let n = l.post(&format!("{f}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": 1, "da": 3, "a": 20 }, "testo": "x", "nota": "y" }))["id"].clone();
    l.del(&format!("{f}/marks/{n}"));
    assert!(notes().is_empty());
    for bad in [json!({ "tipo": "evidenza", "punto": { "parte": 1 }, "testo": "x" }), json!({ "tipo": "evidenza", "punto": { "da": 1, "a": 3 }, "testo": " " }), json!({ "tipo": "evidenza", "punto": { "da": 1, "a": 3 }, "testo": "x", "colore": "nero" })] { assert_eq!(l.no("POST", &format!("{f}/marks"), bad).0, 422); }
    // without the file the quotation stays in the diary
    l.post(&format!("{f}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": 1, "da": 3, "a": 20 }, "testo": "resta" }));
    l.del(&f);
    assert_eq!(notes()[0]["testo"], "resta");
}

/// An EPUB with these chapters, whose spine names them in this order.
fn epub(l: &Lib, css: &str, parts: &[(&str, String)], order: &[usize]) -> String {
    use std::io::Write;
    let path = l.1.join(format!("{}.epub", parts.len() * 1000 + order.len()));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let mut put = |n: &str, s: &str| { z.start_file(n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap(); z.write_all(s.as_bytes()).unwrap(); };
    put("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"l.opf\"/></rootfiles></container>");
    put("l.opf", &format!("<package><metadata><title>Prova</title></metadata><manifest>{}</manifest><spine>{}</spine></package>", parts.iter().enumerate().map(|(i, p)| format!("<item id=\"c{i}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>", p.0)).collect::<String>(), order.iter().map(|i| format!("<itemref idref=\"c{i}\"/>")).collect::<String>()));
    put("s.css", css);
    for (n, s) in parts { put(n, &format!("<html><head><link rel=\"stylesheet\" href=\"s.css\"/></head><body>{s}</body></html>")); }
    z.finish().unwrap();
    let b = l.book(json!({ "titolo": "Prova" }));
    format!("/api/digital/{}", l.post("/api/digital", json!({ "libro_id": b, "percorso": path }))["id"])
}

#[test]
fn the_name_of_a_measure_is_only_a_name() {
    let l = lib();
    let bad = "p{margin</style><img src=x onerror=alert(1)>:1px;padding-x<b:2px;border\\3c:1px;margin-left:2em;border-top-width:1px}";
    let f = epub(&l, bad, &[("a.xhtml", "<p style='margin&lt;/style&gt;:1px;padding:1em'>uno</p>".into())], &[0]);
    let p = l.get(&format!("{f}/part/0"));
    assert_eq!(p["css"], ".libro p{margin-left:2em;border-top-width:1px}\n");
    assert!(p["html"].as_str().unwrap().contains("<p style=\"padding:1em\">uno</p>"), "{p}");
}

#[test]
fn a_book_made_to_be_heavy_is_searched_up_to_a_limit() {
    let l = lib();
    // little to carry, much to open, and not a word of text in it
    let mut parts: Vec<(String, String)> = (0..70).map(|i| (format!("p{i}.xhtml"), format!("<!--{}-->", " ".repeat(1 << 20)))).collect();
    parts.push(("fine.xhtml".into(), "<p>laggiù</p>".into()));
    let parts: Vec<(&str, String)> = parts.iter().map(|p| (p.0.as_str(), p.1.clone())).collect();
    let f = epub(&l, "", &parts, &(0..71).collect::<Vec<_>>());
    let r = l.get(&format!("{f}/find?q=laggi%C3%B9"));
    assert_eq!((&r["items"], &r["altri"]), (&json!([]), &json!(true)), "what was not looked at is said");
    // the same chapter a thousand times is one chapter
    let f = epub(&l, "", &[("a.xhtml", "<p>una volta sola</p>".into())], &[0; 1000]);
    assert_eq!(l.get(&format!("{f}/book"))["parti"].as_array().unwrap().len(), 1);
    assert_eq!(l.get(&format!("{f}/find?q=volta"))["items"].as_array().unwrap().len(), 1);
}

#[test]
fn a_chapter_that_breaks_while_it_opens_is_counted_too() {
    let l = lib();
    let mut parts: Vec<(String, String)> = (0..70).map(|i| (format!("p{i}.xhtml"), format!("<!--{}-->", " ".repeat(1 << 20)))).collect();
    parts.push(("fine.xhtml".into(), "<p>laggiù</p>".into()));
    let parts: Vec<(&str, String)> = parts.iter().map(|p| (p.0.as_str(), p.1.clone())).collect();
    let f = epub(&l, "", &parts, &(0..71).collect::<Vec<_>>());
    // the sums at the end of each part are wrong: it opens to the last byte, and only then it fails
    let kept = std::fs::read_dir(l.1.join("digitali")).unwrap().next().unwrap().unwrap().path();
    let mut b = std::fs::read(&kept).unwrap();
    let mut i = 0;
    while let Some(at) = b[i..].windows(4).position(|w| w == b"PK\x01\x02").map(|x| x + i) {
        let n = u16::from_le_bytes([b[at + 28], b[at + 29]]) as usize;
        if b[at + 46..at + 46 + n].starts_with(b"p") { b[at + 16] ^= 0xff; }
        i = at + 46 + n;
    }
    std::fs::write(&kept, &b).unwrap();
    let r = l.get(&format!("{f}/find?q=laggi%C3%B9"));
    assert_eq!((&r["items"], &r["altri"]), (&json!([]), &json!(true)));
}

#[test]
fn each_one_has_their_place_and_their_marks() {
    let l = lib();
    let (b, f) = with(&l, "pinocchio.epub", json!({ "titolo": "Pinocchio" }));
    let mark = |t: &str| l.post(&format!("{f}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": 1, "da": 3, "a": 20 }, "testo": t, "nota": "" }))["segni"].clone();
    let go = |part: f64| l.put(&format!("{f}/place"), json!({ "punto": { "parte": 1, "da": 7 }, "fatto": part, "secondi": 90 }));
    mark("Di chi la tiene");
    go(0.5);
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].clone();
    let sits = |who: &Value| { l.put("/api/readers/now", json!({ "id": who })); };
    sits(&anna);
    let m = l.get(&format!("{f}/marks"));
    assert_eq!((&m["punto"], &m["fatto"], &m["segni"]), (&json!(null), &json!(null), &json!([])));
    let mine = mark("Di Anna");
    assert_eq!((mine.as_array().unwrap().len(), &mine[0]["testo"]), (1, &json!("Di Anna")));
    go(0.25);
    let i = l.get(&format!("/api/books/{b}"));
    assert!(i["stato_lettura"] == "in_lettura" && i["digitali"][0]["fatto"] == 0.25, "{i}");
    let d = l.get(&format!("/api/books/{b}/diary"));
    assert_eq!((d["sedute"].as_array().unwrap().len(), d["appunti"].as_array().unwrap().len()), (1, 1), "{d}");
    sits(&json!(null));
    let m = l.get(&format!("{f}/marks"));
    assert_eq!((&m["fatto"], m["segni"].as_array().unwrap().len(), &m["segni"][0]["testo"]), (&json!(0.5), 1, &json!("Di chi la tiene")));
    // a mark of somebody else is not there to be taken away
    l.no("DELETE", &format!("{f}/marks/{}", mine[0]["id"]), json!(null));
    l.del(&format!("/api/readers/{anna}"));
    let c = l.0.db();
    assert_eq!(c.query_row("SELECT (SELECT count(*) FROM main.segni) || ' ' || (SELECT count(*) FROM digitali_lettori) || ' ' || (SELECT count(*) FROM main.sedute)", [], |r| r.get::<_, String>(0)).unwrap(), "1 0 1");
}
