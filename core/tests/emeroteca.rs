//! Periodicals: mastheads, years, issues, subscriptions and articles.
mod common;
use common::{lib, Lib, PNG};
use pinakes_core::{emeroteca::{calendar, holdings, issn}, exchange};
use serde_json::{json, Value};

const PDF: &[u8] = b"%PDF-1.4\n%%EOF";
fn ean(twelve: &str) -> String { let n: u32 = twelve.bytes().enumerate().map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 }).sum(); format!("{twelve}{}", (10 - n % 10) % 10) }
fn id(v: Value) -> i64 { v["id"].as_i64().unwrap() }
fn mast(l: &Lib, b: Value) -> i64 { id(l.post("/api/periodicals", b)) }
fn issue(l: &Lib, b: Value) -> i64 { id(l.post("/api/periodicals/issues", b)) }
fn art(l: &Lib, b: Value) -> i64 { id(l.post("/api/periodicals/articles", b)) }
fn field(l: &Lib, m: &str, p: &str, b: Value) -> (u16, String) { let (s, v) = l.call(m, p, b); assert!(s >= 400, "{v}"); (s, v["data"]["field"].as_str().unwrap_or("").into()) }
fn numbers(l: &Lib, q: &str) -> Vec<String> { l.get(&format!("/api/periodicals/issues?{q}"))["items"].as_array().unwrap().iter().map(|x| x["numero"].as_str().unwrap().into()).collect() }

#[test]
fn a_masthead_keeps_what_is_written_and_refuses_what_is_wrong() {
    let l = lib();
    let old = mast(&l, json!({ "titolo": "La Lucerna antica", "anno_inizio": 1950, "anno_fine": 1969 }));
    let genre = l.get("/api/genres")["items"][0]["id"].clone();
    let a = mast(&l, json!({ "titolo": "La Lucerna", "sottotitolo": "mensile di città", "issn": "12345679", "e_issn": "2049-3630", "tipo": "magazine", "periodicita": "mensile", "lingua": "it", "luogo": "Trieste", "direttore": "Ada Marin", "anno_inizio": 1970,
        "precedente_id": old, "genere_id": genre, "classificazione_dewey": "050", "parole_chiave": "città, luce", "sito_web": "https://example.org/", "prezzo_copertina": "3,50", "note_private": "abbonato lo zio", "editori": [{ "nome": "Edizioni del Molo" }, { "nome": "Faro" }] }));
    let v = l.get(&format!("/api/periodicals/{a}"));
    assert!(v["issn"] == "1234-5679" && v["lingua"] == "Italiano" && v["prezzo_copertina"] == 3.5 && v["precedente"]["titolo"] == "La Lucerna antica");
    assert_eq!(v["editori"].as_array().unwrap().iter().map(|e| e["nome"].as_str().unwrap()).collect::<Vec<_>>(), ["Edizioni del Molo", "Faro"]);
    assert_eq!(l.get(&format!("/api/periodicals/{old}"))["seguenti"][0]["id"], a);
    // what cannot be
    for (b, f) in [(json!({ "titolo": " " }), "titolo"), (json!({ "titolo": "X", "issn": "1234-5678" }), "issn"), (json!({ "titolo": "X", "periodicita": "mai" }), "periodicita"), (json!({ "titolo": "X", "sito_web": "javascript:1" }), "sito_web"),
        (json!({ "titolo": "X", "anno_inizio": 1990, "anno_fine": 1980 }), "anno_fine"), (json!({ "titolo": "X", "classificazione_dewey": "x" }), "classificazione_dewey"), (json!({ "titolo": "X", "genere_id": 999_999 }), "genere_id")] { assert_eq!(field(&l, "POST", "/api/periodicals", b), (422, f.into())); }
    assert_eq!(field(&l, "POST", "/api/periodicals", json!({ "titolo": "Un’altra", "issn": "1234-5679" })), (409, "issn".into()));
    assert_eq!(field(&l, "PUT", &format!("/api/periodicals/{old}"), json!({ "precedente_id": a })), (422, "precedente_id".into()), "a ring");
    assert_eq!(l.get("/api/periodicals")["total"], 2, "nothing refused was kept");
    // a field not named stays
    l.put(&format!("/api/periodicals/{a}"), json!({ "luogo": "Gorizia" }));
    let v = l.get(&format!("/api/periodicals/{a}"));
    assert!(v["luogo"] == "Gorizia" && v["direttore"] == "Ada Marin" && v["editori"].as_array().unwrap().len() == 2 && v["tipo"] == "magazine");
}

#[test]
fn the_list_is_searched_narrowed_and_put_in_order() {
    let l = lib();
    let a = mast(&l, json!({ "titolo": "Città aperta", "issn": "1234-5679", "periodicita": "mensile", "lingua": "Italiano, Francese", "anno_inizio": 1980, "note_private": "segretissimo", "editori": [{ "nome": "Faro" }] }));
    mast(&l, json!({ "titolo": "Il Vento", "periodicita": "annuale", "stato": "chiusa", "tipo": "bollettino", "lingua": "Tedesco", "anno_inizio": 1960 }));
    mast(&l, json!({ "titolo": "Barche", "anno_inizio": 1970 }));
    let t = |q: &str| l.titles(&format!("/api/periodicals?{q}"));
    assert_eq!(t(""), ["Barche", "Città aperta", "Il Vento"], "the article does not count in the order");
    assert_eq!(t("sort=anno&dir=desc"), ["Città aperta", "Barche", "Il Vento"]);
    let faro = l.get("/api/publishers?q=faro")["items"][0]["id"].as_i64().unwrap();
    for q in ["q=citta", "q=faro", "q=12345679", "q=1234-5679", "periodicita=mensile", "lingua=Fran%C3%A7ais", &format!("editore={faro}"), &format!("q={}", ean("977123456703"))] { assert_eq!(t(q), ["Città aperta"], "{q}"); }
    for q in ["stato=chiusa", "tipo=bollettino", "lingua=Deutsch"] { assert_eq!(t(q), ["Il Vento"], "{q}"); }
    assert!(t("q=%22citta%22").is_empty() && t("q=%22citt%C3%A0%22") == ["Città aperta"], "between quotes the accents count");
    assert!(t("q=segretissimo").is_empty(), "a private note is not found: who only looks searches here too");
    // a publisher that changes its name is found by the new one, and cannot be thrown away
    l.put(&format!("/api/publishers/{faro}"), json!({ "nome": "Lanterna" }));
    assert!(t("q=lanterna") == ["Città aperta"] && t("q=faro").is_empty());
    assert_eq!(l.no("DELETE", &format!("/api/publishers/{faro}"), Value::Null).0, 409);
    let other = id(l.post("/api/publishers", json!({ "nome": "Lanterna srl" })));
    l.post("/api/publishers/merge", json!({ "tieni": other, "altri": [faro] }));
    assert_eq!(l.get(&format!("/api/periodicals/{a}"))["editori"][0]["id"], other);
    assert_eq!(t("q=srl"), ["Città aperta"]);
    // the numbers beside the names are what one finds
    let s = l.get("/api/periodicals/summary");
    for x in s["tipi"].as_array().unwrap() { assert_eq!(l.get(&format!("/api/periodicals?tipo={}", x["id"].as_str().unwrap()))["total"], x["n"]); }
    for x in s["editori"].as_array().unwrap() { assert_eq!(l.get(&format!("/api/periodicals?editore={}", x["id"]))["total"], x["n"]); }
}

#[test]
fn genres_and_places_that_become_one_take_the_periodicals_along() {
    let l = lib();
    let g = |n: &str| id(l.post("/api/genres", json!({ "nome": n })));
    let (a, b) = (g("Riviste di mare"), g("Riviste di costa"));
    let s = |n: &str| id(l.post("/api/shelves", json!({ "nome": n })));
    let (p, q) = (s("Soffitta"), s("Cantina"));
    let m = mast(&l, json!({ "titolo": "Onde", "genere_id": b, "posizione_id": q }));
    let f = issue(&l, json!({ "testata_id": m, "anno": 2001, "numero": "1", "posizione_id": q }));
    assert_eq!(l.no("DELETE", &format!("/api/genres/{b}"), Value::Null).0, 409);
    l.post("/api/genres/merge", json!({ "tieni": a, "altri": [b] }));
    l.post("/api/shelves/merge", json!({ "tieni": p, "altri": [q] }));
    let v = l.get(&format!("/api/periodicals/{m}"));
    assert!(v["genere"] == "Riviste di mare" && v["posizione_id"] == p);
    assert_eq!(l.get(&format!("/api/periodicals/issues/{f}"))["posizione_id"], p);
    assert_eq!(l.titles("/api/periodicals?q=mare"), ["Onde"]);
}

#[test]
fn issues_are_awaited_arrive_go_missing_and_are_claimed() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde", "periodicita": "mensile" }));
    let gen = format!("/api/periodicals/{m}/generate");
    let dry = l.post(&gen, json!({ "anno": 2019, "prova": 1 }));
    assert!(dry["nuovi"] == 12 && dry["primo"] == "2019-01-01" && dry["ultimo"] == "2019-12-01");
    assert_eq!(l.get(&format!("/api/periodicals/{m}"))["annate"], json!([]), "a trial leaves nothing");
    assert_eq!(l.post(&gen, json!({ "anno": 2019 }))["nuovi"], 12);
    let again = l.post(&gen, json!({ "anno": 2019, "quanti": 13 }));
    assert!(again["nuovi"] == 1 && again["gia"] == 12);
    let l19 = l.get(&format!("/api/periodicals/issues?testata={m}"))["items"].as_array().unwrap().clone();
    assert_eq!(l19.iter().map(|x| x["numero"].as_str().unwrap()).collect::<Vec<_>>()[..11], ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"]);
    let of = |n: usize| l19[n - 1]["id"].as_i64().unwrap();
    let set = |ids: Vec<i64>, s: &str| l.put("/api/periodicals/issues/state", json!({ "ids": ids, "stato": s }));
    assert_eq!(set((1..=8).chain(10..=12).map(of).collect(), "posseduto")["cambiati"], 11);
    set(vec![of(9)], "reclamato");
    set(vec![of(9)], "reclamato");
    let nine = l.get(&format!("/api/periodicals/issues/{}", of(9)));
    assert!(nine["reclami"] == 2 && nine["reclamato_il"].is_string() && nine["prima"] == of(8) && nine["dopo"] == of(10));
    // thirteen was awaited and its year is over: it is late, so it is missing
    let v = l.get(&format!("/api/periodicals/{m}"));
    assert!(v["fascicoli"] == 11 && v["mancano"] == 2 && v["annate"][0]["possiede"] == "1-8, 10-12; lac. 9, 13", "{}", v["annate"][0]);
    assert_eq!(numbers(&l, "stato=mancano"), ["9", "13"]);
    assert_eq!(l.get("/api/periodicals/summary")["mancano"], 2);
    assert!(l.get("/api/periodicals?mancano=1")["total"] == 1 && l.get("/api/periodicals")["items"][0]["mancano"] == 2);
    set(vec![of(9)], "posseduto");
    assert_eq!(numbers(&l, "stato=mancano"), ["13"]);
    // a click taken back is not one more claim
    l.put("/api/periodicals/issues/state", json!({ "ids": [of(9)], "stato": "reclamato", "annulla": 1 }));
    let nine = l.get(&format!("/api/periodicals/issues/{}", of(9)));
    assert!(nine["stato"] == "reclamato" && nine["reclami"] == 2, "{nine}");
    set(vec![of(9)], "posseduto");
    // what is to come is not missing
    let next = chrono::Local::now().format("%Y").to_string().parse::<i32>().unwrap() + 1;
    l.post(&gen, json!({ "anno": next }));
    assert_eq!(numbers(&l, "stato=mancano"), ["13"]);
    // lent, it is still mine; back, nobody has it
    l.put(&format!("/api/periodicals/issues/{}", of(1)), json!({ "stato": "prestato", "prestato_a": "Bruno" }));
    assert_eq!(l.get(&format!("/api/periodicals/{m}"))["fascicoli"], 12);
    set(vec![of(1)], "posseduto");
    assert_eq!(l.get(&format!("/api/periodicals/issues/{}", of(1)))["prestato_a"], Value::Null);
    assert_eq!(l.no("PUT", "/api/periodicals/issues/state", json!({ "ids": [of(1)], "stato": "boh" })).0, 422);
}

#[test]
fn the_days_a_periodical_comes_out() {
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let n = |e: &str, y| calendar(e, y, None).len();
    assert_eq!([n("quotidiano", 2023), n("quotidiano", 2024), n("settimanale", 2020), n("settimanale", 2021), n("quindicinale", 2021), n("mensile", 2021), n("bimestrale", 2021), n("trimestrale", 2021), n("semestrale", 2021), n("annuale", 2021), n("irregolare", 2021)], [365, 366, 53, 52, 24, 12, 6, 4, 2, 1, 0]);
    let fridays = calendar("settimanale", 2021, day("2021-01-08"));
    assert!(fridays.len() == 52 && fridays[51] == day("2021-12-31").unwrap());
    assert_eq!(calendar("trimestrale", 2021, day("2021-03-31"))[1], day("2021-06-30").unwrap());
    for e in ["settimanale", "quindicinale", "mensile"] { assert!(calendar(e, 2026, None).windows(2).all(|w| w[0] < w[1]), "{e}"); }
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Foglio", "periodicita": "irregolare" }));
    let g = format!("/api/periodicals/{m}/generate");
    assert_eq!(field(&l, "POST", &g, json!({ "anno": 2020 })), (422, "quanti".into()));
    assert_eq!(field(&l, "POST", &g, json!({ "anno": 2020, "quanti": 401 })), (422, "quanti".into()));
    assert_eq!(field(&l, "POST", &g, json!({ "anno": 2020, "quanti": 2, "primo": "2019-05-01" })), (422, "primo".into()));
    l.post(&g, json!({ "anno": 2020, "da": 412, "quanti": 3, "stato": "posseduto" }));
    assert_eq!(numbers(&l, "stato=qui"), ["412", "413", "414"]);
}

#[test]
fn an_issue_has_its_codes_its_pictures_and_its_year() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde", "issn": "1234-5679" }));
    let base = ean("977123456700");
    let f = issue(&l, json!({ "testata_id": m, "anno": 2020, "volume": "XII", "numero": "3", "codice": format!("{base} 03"), "titolo": "Speciale fari", "tipo": "speciale", "prezzo": "4,90", "data_pubblicazione": "2020-03-01" }));
    let v = l.get(&format!("/api/periodicals/issues/{f}"));
    assert!(v["codice"] == format!("{base}03") && v["anno"] == 2020 && v["volume"] == "XII" && v["testata"] == "Onde" && v["prezzo"] == 4.9);
    assert_eq!(l.titles("/api/periodicals?q=fari"), ["Onde"], "a special number is found with its masthead");
    let refused = |b: Value| { let mut b = b; b["testata_id"] = json!(m); b["anno"] = json!(2020); field(&l, "POST", "/api/periodicals/issues", b) };
    assert_eq!(refused(json!({ "numero": "3", "volume": "XII" })), (409, "numero".into()));
    assert_eq!(refused(json!({ "numero": "4", "codice": base })), (422, "codice".into()), "the same bars on every number");
    assert_eq!(refused(json!({ "numero": "4", "codice": format!("{base}03") })), (409, "codice".into()));
    assert_eq!(refused(json!({ "numero": "4", "codice": "9771234567009" })), (422, "codice".into()));
    assert_eq!(refused(json!({})), (422, "numero".into()));
    assert_eq!(l.get(&format!("/api/periodicals/{m}"))["annate"].as_array().unwrap().len(), 1, "no year is left by what was refused");
    // the bars say what they are of
    let c = l.get(&format!("/api/periodicals/code?v={base}03"));
    assert!(c["testata"]["id"] == m && c["fascicolo"]["id"] == f && c["numero"] == "3");
    let wait = issue(&l, json!({ "testata_id": m, "anno": 2020, "volume": "XII", "numero": "4", "stato": "atteso" }));
    assert_eq!(l.get(&format!("/api/periodicals/code?v={base}04"))["atteso"]["id"], wait);
    assert_eq!(l.get(&format!("/api/periodicals/code?v={}", ean("977204936300")))["issn"], "2049-3630");
    // pictures and PDF
    assert_eq!(l.send(&format!("/api/periodicals/issues/{f}/cover"), b"no").0, 422);
    let pic = l.send(&format!("/api/periodicals/issues/{f}/cover"), PNG).1["file"].as_str().unwrap().to_string();
    assert!(exchange::safe_name(&pic) && !l.file(&format!("/api/covers/ef{f}?v={pic}")).is_empty());
    assert_eq!(l.get("/api/periodicals")["items"][0]["immagine"], pic, "without a logo the last cover is its face");
    assert_eq!(l.send(&format!("/api/periodicals/issues/{f}/pdf"), PNG).0, 422);
    l.send(&format!("/api/periodicals/issues/{f}/pdf"), PDF);
    assert_eq!(l.file(&format!("/api/periodicals/issues/{f}/pdf")), PDF);
    let second = l.send(&format!("/api/periodicals/issues/{f}/cover"), PNG).1["file"].as_str().unwrap().to_string();
    assert!(l.1.join("copertine").join(&second).exists() && second != pic);
    // to another year by its number
    l.put(&format!("/api/periodicals/issues/{f}"), json!({ "anno": 2021 }));
    assert_eq!(l.get(&format!("/api/periodicals/issues/{f}"))["anno"], 2021);
}

#[test]
fn subscriptions_say_when_they_end_and_go_on() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde" }));
    let day = |n: i64| (chrono::Local::now().date_naive() + chrono::Duration::days(n)).to_string();
    let sub = |b: Value| { let mut b = b; b["testata_id"] = json!(m); id(l.post("/api/periodicals/subscriptions", b)) };
    let near = sub(json!({ "fornitore": "Edicola Sole", "costo": "39,90", "scadenza": day(10) }));
    sub(json!({ "fornitore": "Poste", "scadenza": day(200) }));
    sub(json!({ "fornitore": "Vecchio", "scadenza": day(-90), "attivo": false }));
    let v = l.get("/api/periodicals/subscriptions")["items"].clone();
    assert!(v[0]["id"] == near && v[0]["in_scadenza"] == 1 && v[0]["giorni"] == 10 && v[0]["costo"] == 39.9 && v[1]["in_scadenza"] == 0 && v[2]["in_scadenza"] == 0);
    assert_eq!(l.get("/api/periodicals/summary")["abbonamenti"], json!({ "tutti": 3, "in_scadenza": 1 }));
    let year = sub(json!({ "fornitore": "Annuale", "inizio": "2027-01-01", "scadenza": "2027-12-31" }));
    let next = id(l.post(&format!("/api/periodicals/subscriptions/{year}/renew"), Value::Null));
    let v = l.get(&format!("/api/periodicals/{m}"))["abbonamenti"].clone();
    let of = |i: i64| v.as_array().unwrap().iter().find(|x| x["id"] == i).unwrap().clone();
    assert!(of(next)["inizio"] == "2028-01-01" && of(next)["scadenza"] == "2028-12-31" && of(year)["attivo"] == 0);
    assert_eq!(field(&l, "POST", "/api/periodicals/subscriptions", json!({ "testata_id": m, "fornitore": "X", "inizio": "2027-02-01", "scadenza": "2027-01-01" })), (422, "scadenza".into()));
    assert_eq!(field(&l, "POST", "/api/periodicals/subscriptions", json!({ "testata_id": m })), (422, "fornitore".into()));
    l.del(&format!("/api/periodicals/subscriptions/{near}"));
    assert_eq!(l.get("/api/periodicals/summary")["abbonamenti"]["in_scadenza"], 0);
}

#[test]
fn articles_have_their_people_and_are_quoted() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Arbejderhistorie", "issn": "1234-5679", "luogo": "København" }));
    let f = issue(&l, json!({ "testata_id": m, "anno": 1988, "numero": "31" }));
    let a = art(&l, json!({ "titolo": "Flygtninge", "sottotitolo": "en historie", "fascicolo_id": f, "anno": 1900, "pagine": "pp. 18-38", "doi": "https://doi.org/10.1234/ABC.5", "parole_chiave": "esilio, nord", "abstract": "Il testo parla di\nmigranti.", "autori": [{ "nome": "Hans Uwe Petersen" }, { "nome": "Lise Holm", "ruolo": "traduttore" }] }));
    let v = l.get(&format!("/api/periodicals/articles/{a}"));
    assert!(v["testata"] == "Arbejderhistorie" && v["di_anno"] == 1988 && v["di_numero"] == "31" && v["pagine"] == "18-38" && v["doi"] == "10.1234/abc.5", "the issue says when: {v}");
    let q: Vec<&str> = v["citazioni"].as_array().unwrap().iter().map(|x| x["testo"].as_str().unwrap()).collect();
    assert_eq!(q, [
        "Petersen, H. U. (1988). Flygtninge: en historie. Arbejderhistorie, 31, 18–38. https://doi.org/10.1234/abc.5",
        "Petersen, Hans Uwe. 1988. “Flygtninge: en historie.” Arbejderhistorie no. 31: 18–38. https://doi.org/10.1234/abc.5",
        "Petersen, H.U. (1988) 'Flygtninge: en historie', Arbejderhistorie, (31), pp. 18–38. doi:10.1234/abc.5",
        "Petersen, Hans Uwe. “Flygtninge: en historie.” Arbejderhistorie, no. 31, 1988, pp. 18–38. https://doi.org/10.1234/abc.5",
    ]);
    let ris = String::from_utf8(l.file(&format!("/api/periodicals/articles/{a}/ris"))).unwrap();
    for x in ["TY  - JOUR\r\n", "AU  - Petersen, Hans Uwe\r\n", "A4  - Holm, Lise\r\n", "JF  - Arbejderhistorie\r\n", "SP  - 18\r\n", "EP  - 38\r\n", "KW  - nord\r\n", "AB  - Il testo parla di migranti.\r\n", "ER  - \r\n"] { assert!(ris.contains(x), "{x} {ris}"); }
    assert!(!ris.contains("AU  - Holm"));
    // found by every word that is in it, and by who wrote it
    let t = |q: &str| l.titles(&format!("/api/periodicals/articles?{q}"));
    let who = l.get("/api/authors?q=petersen")["items"][0]["id"].as_i64().unwrap();
    for q in ["q=migranti", "q=petersen", "q=arbejder", "q=esilio", &format!("autore={who}"), &format!("fascicolo={f}"), &format!("testata={m}")] { assert_eq!(t(q), ["Flygtninge"], "{q}"); }
    l.put(&format!("/api/authors/{who}"), json!({ "nome": "Hans Uwe Nielsen" }));
    assert!(t("q=nielsen").len() == 1 && t("q=petersen").is_empty());
    assert_eq!(l.no("DELETE", &format!("/api/authors/{who}"), Value::Null).0, 409);
    let same = id(l.post("/api/authors", json!({ "nome": "H. Nielsen" })));
    l.post("/api/authors/merge", json!({ "tieni": same, "altri": [who] }));
    assert_eq!(t(&format!("autore={same}")), ["Flygtninge"]);
    for (b, f) in [(json!({ "titolo": "X", "doi": "abc" }), "doi"), (json!({ "titolo": "" }), "titolo"), (json!({ "titolo": "X", "url": "ftp://x" }), "url")] { assert_eq!(field(&l, "POST", "/api/periodicals/articles", b), (422, f.into())); }
    // an article of something that is not here
    let o = art(&l, json!({ "titolo": "Solo", "contenitore": "Rivista lontana", "anno": 2001, "numero": "2" }));
    let v = l.get(&format!("/api/periodicals/articles/{o}"));
    assert!(v["testata"] == "Rivista lontana" && v["di_numero"] == "2" && v["citazioni"][0]["testo"] == "Solo. (2001). Rivista lontana, 2.", "{}", v["citazioni"]);
    l.send(&format!("/api/periodicals/articles/{o}/pdf"), PDF);
    assert_eq!(l.file(&format!("/api/periodicals/articles/{o}/pdf")), PDF);
}

#[test]
fn what_goes_leaves_the_articles_with_their_place() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde", "issn": "1234-5679" }));
    let f = issue(&l, json!({ "testata_id": m, "anno": 1999, "volume": "4", "numero": "7" }));
    let pic = l.send(&format!("/api/periodicals/issues/{f}/cover"), PNG).1["file"].as_str().unwrap().to_string();
    let a = art(&l, json!({ "titolo": "Il molo", "fascicolo_id": f }));
    l.del(&format!("/api/periodicals/issues/{f}"));
    let v = l.get(&format!("/api/periodicals/articles/{a}"));
    assert!(v["testata"] == "Onde" && v["di_anno"] == 1999 && v["di_volume"] == "4" && v["di_numero"] == "7", "{v}");
    assert!(l.1.join("copertine").join(&pic).exists(), "the copy made before still names it");
    issue(&l, json!({ "testata_id": m, "anno": 1999, "volume": "4", "numero": "8" }));
    let y = l.get(&format!("/api/periodicals/{m}"))["annate"][0]["id"].clone();
    l.put(&format!("/api/periodicals/years/{y}"), json!({ "rilegata": true, "consistenza": "completa" }));
    assert_eq!(l.get(&format!("/api/periodicals/{m}"))["annate"][0]["rilegata"], 1);
    l.del(&format!("/api/periodicals/years/{y}"));
    assert_eq!(l.get("/api/periodicals/issues")["total"], 0);
    l.del(&format!("/api/periodicals/{m}"));
    let v = l.get(&format!("/api/periodicals/articles/{a}"));
    assert!(v["testata"] == "Onde" && v["di_issn"] == "1234-5679" && v["testata_id"].is_null());
    assert_eq!(l.titles("/api/periodicals/articles?q=onde"), ["Il molo"]);
    assert_eq!(l.get("/api/parts")["emeroteca"], 1);
}

#[test]
fn two_mastheads_become_one_and_lose_nothing() {
    let l = lib();
    let a = mast(&l, json!({ "titolo": "Onde", "note_private": "mia" }));
    let b = mast(&l, json!({ "titolo": "Onde (doppia)", "issn": "1234-5679", "note_private": "tua", "precedente_id": a, "editori": [{ "nome": "Faro" }] }));
    let c = mast(&l, json!({ "titolo": "Onde nuove", "precedente_id": b }));
    let f = |m: i64, y: i64, n: &str, s: &str| issue(&l, json!({ "testata_id": m, "anno": y, "numero": n, "stato": s }));
    f(a, 2000, "1", "posseduto"); f(a, 2000, "2", "atteso"); f(a, 2000, "3", "posseduto");
    let one = f(b, 2000, "1", "posseduto"); let two = f(b, 2000, "2", "posseduto"); f(b, 2000, "3", "mancante"); f(b, 2001, "1", "posseduto");
    let x = art(&l, json!({ "titolo": "Il molo", "fascicolo_id": one }));
    id(l.post("/api/periodicals/subscriptions", json!({ "testata_id": b, "fornitore": "Poste" })));
    l.post(&format!("/api/periodicals/{a}/merge"), json!({ "ids": [b] }));
    let v = l.get(&format!("/api/periodicals/{a}"));
    assert!(v["issn"] == "1234-5679" && v["note_private"] == "mia\ntua" && v["editori"][0]["nome"] == "Faro" && v["precedente_id"].is_null() && v["abbonamenti"].as_array().unwrap().len() == 1, "{v}");
    assert_eq!(numbers(&l, &format!("testata={a}")), ["1", "1", "1 (2)", "2", "3"], "2001, then 2000: two real ones both stay, a mere wait gives way");
    assert_eq!(l.get(&format!("/api/periodicals/issues/{two}"))["testata_id"], a);
    assert_eq!(l.get(&format!("/api/periodicals/articles/{x}"))["di_numero"], "1 (2)");
    assert_eq!(l.get(&format!("/api/periodicals/{c}"))["precedente_id"], a);
    assert_eq!(l.call("GET", &format!("/api/periodicals/{b}"), Value::Null).0, 404);
    assert_eq!(l.no("POST", &format!("/api/periodicals/{a}/merge"), json!({ "ids": [a] })).0, 422);
}

#[test]
fn out_and_in_again_all_is_the_same() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde; e venti", "issn": "1234-5679", "periodicita": "mensile", "lingua": "Italiano", "descrizione": "=cose \"tra virgolette\"\ne a capo", "prezzo_copertina": 2.5, "editori": [{ "nome": "Faro" }, { "nome": "Molo" }] }));
    let n = mast(&l, json!({ "titolo": "A nuova onda", "precedente_id": m }));
    let y = issue(&l, json!({ "testata_id": m, "anno": 2000, "volume": "I", "numero": "1", "titolo": "Primo", "stato": "posseduto", "condizione": "in_restauro", "prezzo": 3.2, "data_pubblicazione": "2000-01-15" }));
    issue(&l, json!({ "testata_id": m, "anno": 2000, "volume": "I", "titolo": "Fuori numero" }));
    art(&l, json!({ "titolo": "Il molo", "fascicolo_id": y, "pagine": "3-9", "autori": [{ "nome": "Ada Marin" }, { "nome": "Ugo Riva" }] }));
    let get = |l: &Lib, w: &str| l.file(&format!("/api/periodicals/export?cosa={w}"));
    let o = lib();
    let put = |w: &str, b: &[u8], run: u8| { let (s, v) = o.send(&format!("/api/periodicals/import?cosa={w}&esegui={run}"), b); assert_eq!(s, 200, "{v}"); v };
    let all = ["testate", "fascicoli", "articoli"];
    for w in all {
        let f = get(&l, w);
        let dry = put(w, &f, 0);
        assert!(dry["errori"] == json!([]) && dry["colonne_ignote"] == json!([]), "{dry}");
        assert_eq!(put(w, &f, 1)["nuovi"], dry["nuovi"]);
        assert_eq!(put(w, &f, 1)["nuovi"], 0, "{w}: the same file twice makes no twins");
    }
    for w in all { assert_eq!(String::from_utf8(get(&o, w)).unwrap(), String::from_utf8(get(&l, w)).unwrap(), "{w}"); }
    assert!(l.get(&format!("/api/periodicals/{n}"))["precedente_id"] == m);
    // other names of the columns, other separators; a wrong row is told and the others come in
    let v = put("articoli", "title;authors;container_title;issue;year;doi\nIl faro;Ada Marin | Ugo Riva;Lontano;3;1970;\nRotto;;;;millenovecento;\n".as_bytes(), 1);
    assert!(v["nuovi"] == 1 && v["errori"][0]["riga"] == 3 && v["errori"][0]["campo"] == "anno", "{v}");
    assert_eq!(o.titles("/api/periodicals/articles?q=lontano"), ["Il faro"]);
    assert_eq!(o.send("/api/periodicals/import?cosa=testate", b"a,b\n1,2").0, 422);
    let k = String::from_utf8(get(&l, "kbart")).unwrap();
    assert!(k.starts_with("publication_title\tprint_identifier\t") && k.lines().count() == 3 && k.contains("Onde; e venti\t1234-5679\t\t2000\tI\t1\t") && k.contains("2000: 1, s.n."), "{k}");
}

#[test]
fn a_copy_carries_everything_and_trusts_nothing() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde" }));
    let f = issue(&l, json!({ "testata_id": m, "anno": 2000, "numero": "1" }));
    let a = art(&l, json!({ "titolo": "Il molo", "fascicolo_id": f }));
    let logo = l.send(&format!("/api/periodicals/{m}/logo"), PNG).1["file"].as_str().unwrap().to_string();
    l.send(&format!("/api/periodicals/issues/{f}/cover"), PNG);
    l.send(&format!("/api/periodicals/issues/{f}/pdf"), PDF);
    l.send(&format!("/api/periodicals/articles/{a}/pdf"), PDF);
    let zip = l.1.join("tutto.zip");
    exchange::backup_to(&l.0, &zip).unwrap();
    let o = lib();
    exchange::restore(&o.0, std::fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(o.file(&format!("/api/periodicals/issues/{f}/pdf")), PDF);
    assert_eq!(o.file(&format!("/api/periodicals/articles/{a}/pdf")), PDF);
    assert!(!o.file(&format!("/api/covers/et{m}?v={logo}")).is_empty());
    assert_eq!(std::fs::read_dir(o.1.join("copertine")).unwrap().filter(|e| e.as_ref().unwrap().path().is_file()).count(), 4);
    // names that lead elsewhere, and a ring of mastheads
    let b = mast(&l, json!({ "titolo": "Venti", "precedente_id": m }));
    l.0.db().execute_batch(&format!("UPDATE emeroteca_testate SET logo = '../biblioteca.db', precedente_id = {b} WHERE id = {m}; UPDATE emeroteca_articoli SET pdf = '../../x.pdf'; UPDATE emeroteca_fascicoli SET pdf = 'ep1-1.exe'")).unwrap();
    let bad = l.1.join("male.zip");
    exchange::backup_to(&l.0, &bad).unwrap();
    exchange::restore(&o.0, std::fs::File::open(&bad).unwrap()).unwrap();
    let v = o.get(&format!("/api/periodicals/{m}"));
    assert!(v["logo"].is_null() && v["precedente_id"].is_null());
    assert!(o.get(&format!("/api/periodicals/articles/{a}"))["ha_pdf"] == false && o.get(&format!("/api/periodicals/issues/{f}"))["pdf"].is_null());
}

#[test]
fn codes_and_holdings() {
    assert_eq!(issn("issn 2049-3630").as_deref(), Some("2049-3630"));
    assert_eq!(issn("1050124x").as_deref(), Some("1050-124X"));
    assert!(issn("2049-3631").is_none() && issn("20493630x").is_none());
    let h = |l: &[(&str, bool)]| holdings(&l.iter().map(|(n, b)| (n.to_string(), *b)).collect::<Vec<_>>());
    assert_eq!(h(&[("1", true), ("2", true), ("4", true), ("3", false), ("Extra", true), ("", true)]), "1-2, 4, Extra, s.n.; lac. 3");
    assert_eq!(h(&[]), "");
}

/// What is typed where one searches may begin like a barcode and not be one: it is words to look for, never a fault.
#[test]
fn what_only_looks_like_a_barcode_is_looked_for_as_words() {
    let l = lib();
    let m = mast(&l, json!({ "titolo": "Onde", "issn": "1234-5679" }));
    // a letter with an accent after twelve figures, signs, figures of other alphabets
    for q in ["977123456702é", "977-----------", "９７７１２３４５６７００５", "97712345670٠٥", "977123456700\u{1F4D6}"] {
        let (s, v) = l.call("GET", &format!("/api/periodicals?q={q}"), Value::Null);
        assert_eq!((s, v["items"].as_array().map(Vec::len)), (200, Some(0)), "{q}: {v}");
        assert_ne!(l.call("GET", &format!("/api/periodicals/code?v={q}"), Value::Null).0, 500, "{q}");
    }
    assert_eq!(l.titles(&format!("/api/periodicals?q={}", ean("977123456700"))), ["Onde"]);
    // nor are they the bars of an issue
    for code in ["９７７１２３４５６７００５", "٩٧٧١٢٣٤٥٦٧٠٠٥"] {
        assert_eq!(field(&l, "POST", "/api/periodicals/issues", json!({ "testata_id": m, "anno": 2020, "numero": "1", "codice": code })), (422, "codice".into()), "{code}");
    }
}
