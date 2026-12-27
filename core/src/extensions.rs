//! Extensions: a file that adds a catalogue, a way in, a way out, a look or a language. It is a description, never a
//! program: what it may say is listed here, and what is not listed is refused. Each part needs one or two permissions,
//! given one at a time; without its permission a part does nothing. The format is in docs/EXTENSIONS.md.
use crate::{db, exchange, lang, scrape, text, words, Error, Res};
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// Everything about them is in one setting, which stays on this computer (exchange::KEYS): a library that comes from
/// somewhere else never brings an extension already allowed.
const SETTING: &str = "estensioni";
const LARGE: usize = 1024 * 1024;
const MOST: usize = 30;

/// What is wrong, and where in the file.
fn wrong(at: impl Into<String>) -> Error { Error::new(422, "Il file non è un’estensione valida.").with(json!({ "dove": at.into() })) }

fn all(c: &Connection) -> Res<Map<String, Value>> {
    Ok(db::setting(c, SETTING)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}
fn keep(c: &Connection, m: &Map<String, Value>) -> Res<()> { db::set_setting(c, SETTING, &if m.is_empty() { String::new() } else { serde_json::to_string(m)? }) }

fn gone() -> Error { Error::new(404, "Elemento non trovato.") }

// ---- what a file may say ------------------------------------------------------

/// The names of `v` must be among these: a word that is not understood is a mistake or a trick, and is never skipped.
fn only(v: &Value, at: &str, names: &[&str]) -> Res<()> {
    let o = v.as_object().ok_or_else(|| wrong(at))?;
    match o.keys().find(|k| !names.contains(&k.as_str())) { Some(k) => Err(wrong(format!("{at}.{k}"))), None => Ok(()) }
}
/// A line of text: nothing in it moves the text around it, or hides.
fn line(v: &Value, at: &str, max: usize, needed: bool) -> Res<()> {
    let ok = match v { Value::Null => !needed, Value::String(s) => (!needed || !text::trim(s).is_empty()) && s.chars().count() <= max && !s.chars().any(odd), _ => false };
    if ok { Ok(()) } else { Err(wrong(at)) }
}
fn odd(c: char) -> bool { c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}') }
fn word<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn pairs<'a>(v: &'a Value, at: &str, max: usize) -> Res<&'a Map<String, Value>> { v.as_object().filter(|o| !o.is_empty() && o.len() <= max).ok_or_else(|| wrong(at)) }

/// The fields a catalogue may fill, by the names `scrape::custom` reads.
const GIVEN: [&str; 17] = ["titolo", "sottotitolo", "autori", "curatori", "traduttore", "illustratore", "editore", "anno", "numero_pagine", "lingua", "edizione", "luogo", "descrizione", "formato", "dimensioni", "argomenti", "copertina_url"];
/// The kinds of file that can be written: none of them is something a computer runs or a browser obeys.
const WRITTEN: [&str; 10] = ["bib", "ris", "txt", "csv", "tsv", "json", "xml", "md", "tex", "yaml"];
const COLOURS: [(&str, &str, &str, &str); 11] = [
    ("fondo", "--page", "#ffffff", "#17141a"), ("barra", "--nav", "#faf8f9", "#1d1920"), ("tenue", "--soft", "#f1edef", "#2a252d"), ("scheda", "--card", "#ffffff", "#252029"),
    ("bordo", "--line", "#e2dce0", "#3d3741"), ("campo", "--field", "#8b8390", "#8b8390"), ("titoli", "--ink", "#1b1720", "#f5f1f4"), ("forte", "--ink2", "#2d2630", "#ddd6dc"),
    ("testo", "--text", "#5d5662", "#bdb5bf"), ("minore", "--muted", "#6b6470", "#aea6b0"), ("accento", "--magenta", "#d70161", "#ff78ae"),
];
/// The colours of the page that a theme cannot change, and that have to be read on it.
const FIXED: [(&str, &str); 3] = [("#1d6b45", "#6ecb9b"), ("#8a4b00", "#f0a860"), ("#a8123a", "#ff93a7")];

fn colour(s: &str) -> Option<f64> {
    if !re!(r"\A#[0-9a-fA-F]{6}\z").is_match(s) { return None; }
    let v = |i: usize| { let v = u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0) as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    Some(0.2126 * v(1) + 0.7152 * v(3) + 0.0722 * v(5))
}
fn apart(a: f64, b: f64) -> f64 { (a.max(b) + 0.05) / (a.min(b) + 0.05) }

/// A theme is read whole: what it leaves out is the colour of the program, and every word stands out on every ground.
fn theme(v: &Value, at: &str) -> Res<()> {
    only(v, at, &["tipo", "nome", "chiaro", "scuro"])?;
    if v["chiaro"].is_null() && v["scuro"].is_null() { return Err(wrong(at)); }
    for (mode, dark) in [("chiaro", false), ("scuro", true)] {
        if v[mode].is_null() { continue; }
        let at = format!("{at}.{mode}");
        only(&v[mode], &at, &COLOURS.map(|c| c.0))?;
        let mut l = HashMap::new();
        for (k, _, light, night) in COLOURS {
            let own = &v[mode][k];
            l.insert(k, if own.is_null() { colour(if dark { night } else { light }) } else { own.as_str().and_then(colour) }.ok_or_else(|| wrong(format!("{at}.{k}")))?);
        }
        if dark && l["fondo"] > 0.1 || !dark && l["fondo"] < 0.6 { return Err(wrong(format!("{at}.fondo"))); }
        let fixed: Vec<(&str, f64)> = FIXED.iter().filter_map(|f| Some(("fondo", colour(if dark { f.1 } else { f.0 })?))).collect();
        for ground in ["fondo", "barra", "tenue", "scheda"] {
            for (k, ink) in ["titoli", "forte", "testo", "minore", "accento"].map(|k| (k, l[k])).into_iter().chain(fixed.iter().copied()) {
                if apart(ink, l[ground]) < 4.5 { return Err(wrong(format!("{at}.{} / {ground}", k))); }
            }
        }
        if apart(l["campo"], l["fondo"]) < 3.0 { return Err(wrong(format!("{at}.campo"))); }
    }
    Ok(())
}

fn catalogue(v: &Value, at: &str) -> Res<()> {
    only(v, at, &["tipo", "nome", "indirizzo", "chiave", "radice", "campi", "copertine"])?;
    let u = word(v, "indirizzo");
    let host = host(v).filter(|_| u.contains("{isbn}") && !u.contains('#') && u.len() <= 500 && scrape::custom_url_ok(u));
    if host.is_none() { return Err(wrong(format!("{at}.indirizzo"))); }
    let known = |n: &str| ["Google Books", "Europeana", scrape::CUSTOM].contains(&n) || scrape::catalogues().contains(&n);
    if known(word(v, "nome")) { return Err(wrong(format!("{at}.nome"))); }
    if !v["chiave"].is_null() {
        only(&v["chiave"], &format!("{at}.chiave"), &["intestazione", "prefisso"])?;
        let h = word(&v["chiave"], "intestazione");
        if h != "Authorization" && !re!(r"\AX-[A-Za-z0-9-]{1,40}\z").is_match(h) { return Err(wrong(format!("{at}.chiave.intestazione"))); }
        if !v["chiave"]["prefisso"].is_null() && !re!(r"\A[A-Za-z]{1,20} \z").is_match(word(&v["chiave"], "prefisso")) { return Err(wrong(format!("{at}.chiave.prefisso"))); }
    }
    let path = |v: &Value, at: String| if v.as_str().is_some_and(|s| s.len() <= 200 && (s.is_empty() || s.starts_with('/')) && !s.chars().any(odd)) { Ok(()) } else { Err(wrong(at)) };
    if !v["radice"].is_null() { path(&v["radice"], format!("{at}.radice"))?; }
    for (k, p) in pairs(&v["campi"], &format!("{at}.campi"), GIVEN.len())? {
        if !GIVEN.contains(&k.as_str()) { return Err(wrong(format!("{at}.campi.{k}"))); }
        path(p, format!("{at}.campi.{k}"))?;
    }
    if v["campi"]["titolo"].is_null() { return Err(wrong(format!("{at}.campi.titolo"))); }
    if !v["copertine"].is_null() {
        let l = v["copertine"].as_array().filter(|l| l.len() <= 3).ok_or_else(|| wrong(format!("{at}.copertine")))?;
        if !l.iter().all(|h| h.as_str().is_some_and(|h| h.len() <= 200 && re!(r"\A([a-z0-9-]+\.)+[a-z]{2,}\z").is_match(h))) { return Err(wrong(format!("{at}.copertine"))); }
    }
    Ok(())
}
/// The machine asked, which is the same whatever the code.
fn host(v: &Value) -> Option<String> {
    let of = |n: &str| url::Url::parse(&word(v, "indirizzo").replace("{isbn}", n)).ok()?.host_str().map(String::from);
    of("9780000000002").filter(|h| of("0") == Some(h.clone()))
}

/// Without one of these a row says nothing.
const CODED: [&str; 4] = ["titolo", "isbn13", "isbn10", "ean"];
fn way_in(v: &Value, at: &str) -> Res<()> {
    only(v, at, &["tipo", "nome", "colonne", "valori", "fissi"])?;
    let field = |k: &str, at: &str| if exchange::field(k) { Ok(()) } else { Err(wrong(format!("{at}.{k}"))) };
    for (h, k) in pairs(&v["colonne"], &format!("{at}.colonne"), 100)? { field(k.as_str().unwrap_or(""), &format!("{at}.colonne.{h}"))?; }
    if !v["colonne"].as_object().into_iter().flat_map(|o| o.values()).any(|k| CODED.iter().any(|x| k == x)) { return Err(wrong(format!("{at}.colonne"))); }
    if !v["valori"].is_null() {
        for (k, m) in pairs(&v["valori"], &format!("{at}.valori"), 100)? {
            field(k, &format!("{at}.valori"))?;
            for (from, to) in pairs(m, &format!("{at}.valori.{k}"), 200)? { line(to, &format!("{at}.valori.{k}.{from}"), 200, false)?; }
        }
    }
    if !v["fissi"].is_null() { for (k, x) in pairs(&v["fissi"], &format!("{at}.fissi"), 100)? { field(k, &format!("{at}.fissi"))?; line(x, &format!("{at}.fissi.{k}"), 200, true)?; } }
    Ok(())
}

/// What a way out can write of an item. The notes kept for oneself and the loans are not among them.
const TOLD: [&str; 33] = ["numero", "titolo", "sottotitolo", "autori", "primo_autore", "traduttori", "illustratori", "curatori", "editore", "anno", "isbn", "isbn13", "isbn10", "ean", "issn", "lingua", "genere", "collana", "numero_serie",
    "luogo", "edizione", "pagine", "formato", "descrizione", "parole_chiave", "dewey", "tipo", "prezzo", "valore", "posizione", "stato_lettura", "voto", "recensione"];
fn blanks(s: &str) -> Vec<&str> { re!(r"%([a-z0-9_]*)%").captures_iter(s).map(|m| m.get(1).map_or("", |m| m.as_str())).filter(|k| !k.is_empty()).collect() }

fn way_out(v: &Value, at: &str) -> Res<()> {
    only(v, at, &["tipo", "nome", "estensione", "protezione", "inizio", "righe", "tra", "fine", "unione"])?;
    if !WRITTEN.contains(&word(v, "estensione")) { return Err(wrong(format!("{at}.estensione"))); }
    if !v["protezione"].is_null() && !["nessuna", "xml", "json", "csv", "bibtex"].contains(&word(v, "protezione")) { return Err(wrong(format!("{at}.protezione"))); }
    let kind = word(v, "estensione");
    // in a table the safety follows from the kind of file, and is not for the extension to choose
    if ["csv", "tsv"].contains(&kind) && !v["protezione"].is_null() && v["protezione"] != "csv" { return Err(wrong(format!("{at}.protezione"))); }
    let piece = |v: &Value, at: String, max: usize| if v.as_str().is_some_and(|s| s.len() <= max && !s.chars().any(|c| odd(c) && !matches!(c, '\n' | '\t' | '\r'))) { Ok(()) } else { Err(wrong(at)) };
    for k in ["inizio", "tra", "fine", "unione"] { if !v[k].is_null() { piece(&v[k], format!("{at}.{k}"), 4000)?; } }
    let l = v["righe"].as_array().filter(|l| !l.is_empty() && l.len() <= 100).ok_or_else(|| wrong(format!("{at}.righe")))?;
    for (i, r) in l.iter().enumerate() {
        piece(r, format!("{at}.righe[{i}]"), 1000)?;
        if let Some(k) = blanks(r.as_str().unwrap_or("")).iter().find(|k| !TOLD.contains(k)) { return Err(wrong(format!("{at}.righe[{i}]: %{k}%"))); }
    }
    if ["csv", "tsv"].contains(&kind) && !table(v, kind == "tsv") { return Err(wrong(format!("{at}.righe"))); }
    Ok(())
}

/// Where one is in a table: at the beginning of a cell, in one without quotes, at the beginning of one in quotes, in it, after it.
#[derive(Clone, Copy, PartialEq)]
enum Cell { New, Bare, Open, Quoted, Shut }
/// What a spreadsheet takes for a calculation when a cell begins with it.
const SUM: [char; 4] = ['=', '+', '-', '@'];

/// Whether every value of a table stays in its cell and no cell begins as a calculation, whichever lines are left out. In a csv the
/// values stand in quotes; a tsv has none, since the tabs in the values become spaces.
fn table(v: &Value, tabs: bool) -> bool {
    use Cell::*;
    let through = |mut at: Cell, s: &str| -> Option<Cell> {
        for c in re!(r"%([a-z0-9_]*)%").replace_all(s, |m: &regex::Captures| if m[1].is_empty() { "%" } else { "\0" }).chars() {
            at = match (at, c) {
                (Open | Quoted, '"') => Shut,
                (Shut, '"') => Quoted,
                (Open, c) if SUM.contains(&c) => return None,
                (Open, ' ' | '\t' | '\n' | '\r') => Open,
                (Open | Quoted, _) => Quoted,
                (_, '\t' | '\n' | '\r') => New,
                (_, ',' | ';') if !tabs => New,
                (New, '"') if !tabs => Open,
                (Shut, _) | (_, '"') => return None,
                (New, c) if SUM.contains(&c) => return None,
                (New, ' ') => New,
                (_, '\0') if !tabs => return None,
                _ => Bare,
            };
        }
        Some(at)
    };
    let all = |from: &[Cell], s: &str| -> Option<Vec<Cell>> { let mut l = vec![]; for a in from { let b = through(*a, s)?; if !l.contains(&b) { l.push(b); } } Some(l) };
    let run = || -> Option<bool> {
        let mut now = all(&[New], word(v, "inizio"))?;
        // an item after another, until nothing new can happen
        let mut ends = now.clone();
        for turn in 0..6 {
            if turn > 0 { now = all(&now, word(v, "tra"))?; }
            for r in v["righe"].as_array()?.iter().filter_map(Value::as_str) {
                let mut then = all(&now, r)?;
                if !blanks(r).is_empty() { for c in &now { if !then.contains(c) { then.push(*c); } } }
                now = then;
            }
            for c in &now { if !ends.contains(c) { ends.push(*c); } }
        }
        Some(all(&ends, word(v, "fine"))?.iter().all(|c| !matches!(c, Open | Quoted)))
    };
    run() == Some(true)
}

fn tongue(v: &Value, at: &str) -> Res<()> {
    only(v, at, &["tipo", "nome", "codice", "frasi"])?;
    let l = word(v, "codice");
    if !re!(r"\A[a-z]{2,3}\z").is_match(l) || words::LANGS.contains(&l) { return Err(wrong(format!("{at}.codice"))); }
    let known = known();
    let holes = |s: &str| { let mut v: Vec<&str> = re!(r"\{\w+\}").find_iter(s).map(|m| m.as_str()).collect(); v.sort_unstable(); v.join("") };
    for (k, s) in pairs(&v["frasi"], &format!("{at}.frasi"), 6000)? {
        line(s, &format!("{at}.frasi.{k}"), 2000, false)?;
        let s = s.as_str().unwrap_or("");
        // a sentence also goes in the name of a file and in a page: it brings no path and no tag that the Italian has not
        if ['/', '\\', '<', '>'].iter().any(|c| s.contains(*c) && !k.contains(*c)) { return Err(wrong(format!("{at}.frasi.{k}"))); }
        if !s.is_empty() && known.contains_key(k) && holes(k) != holes(s) { return Err(wrong(format!("{at}.frasi.{k}"))); }
    }
    Ok(())
}
/// Every sentence of the program, with the English one: a language that lacks some is completed with these.
fn known() -> HashMap<String, String> { serde_json::from_str(words::sheet("en")).unwrap_or_default() }

/// Reads a file, and refuses it whole at the first thing that is not as it should be.
pub fn read(bytes: &[u8]) -> Res<Value> {
    if bytes.len() > LARGE { return Err(wrong("1 MB")); }
    let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).map_err(|e| wrong(format!("JSON, {}:{}", e.line(), e.column())))?;
    only(&v, "", &["formato", "versione", "id", "nome", "autore", "descrizione", "sito", "rilascio", "parti"])?;
    if v["formato"] != "pinakes-estensione" { return Err(wrong("formato")); }
    if v["versione"] != 1 { return Err(wrong("versione")); }
    if !re!(r"\A[a-z0-9][a-z0-9-]{1,39}\z").is_match(word(&v, "id")) { return Err(wrong("id")); }
    line(&v["nome"], "nome", 60, true)?; line(&v["autore"], "autore", 80, false)?; line(&v["descrizione"], "descrizione", 500, false)?; line(&v["rilascio"], "rilascio", 20, false)?;
    let site = |s: &str| s.len() <= 300 && url::Url::parse(s).is_ok_and(|u| u.scheme() == "https" && scrape::allowed(&u).is_ok());
    if !v["sito"].is_null() && !site(word(&v, "sito")) { return Err(wrong("sito")); }
    let parts = v["parti"].as_array().filter(|p| !p.is_empty() && p.len() <= 10).ok_or_else(|| wrong("parti"))?;
    for (i, p) in parts.iter().enumerate() {
        let at = format!("parti[{i}]");
        line(&p["nome"], &format!("{at}.nome"), 60, true)?;
        match word(p, "tipo") {
            "catalogo" => catalogue(p, &at)?, "importazione" => way_in(p, &at)?, "esportazione" => way_out(p, &at)?, "tema" => theme(p, &at)?, "lingua" => tongue(p, &at)?,
            _ => return Err(wrong(format!("{at}.tipo"))),
        }
    }
    Ok(v)
}

/// What a file asks to be allowed, one thing for each: `id` names it, the rest is what the person has to know.
fn wishes(v: &Value) -> Vec<Value> {
    let mut out = vec![];
    for (i, p) in v["parti"].as_array().into_iter().flatten().enumerate() {
        let one = |kind: &str, more: Value| { let mut o = json!({ "id": format!("{kind}:{i}"), "tipo": kind, "parte": i, "nome": p["nome"] }); if let (Some(o), Some(m)) = (o.as_object_mut(), more.as_object()) { o.extend(m.clone()); } o };
        match word(p, "tipo") {
            "catalogo" => {
                out.push(one("rete", json!({ "macchine": [host(p)], "chiave": !p["chiave"].is_null() })));
                if !p["campi"]["copertina_url"].is_null() { out.push(one("copertine", json!({ "macchine": pictures(p) }))); }
            }
            "importazione" => { let mut l: Vec<&Value> = vec![]; for x in p["colonne"].as_object().into_iter().flat_map(|o| o.values()) { if !l.contains(&x) { l.push(x) } } out.push(one("importa", json!({ "campi": l }))); }
            "esportazione" => { let mut l: Vec<&str> = vec![]; for x in p["righe"].as_array().into_iter().flatten().filter_map(|r| r.as_str()).flat_map(blanks) { if !l.contains(&x) { l.push(x) } } out.push(one("esporta", json!({ "campi": l, "file": p["estensione"] }))); }
            "tema" => out.push(one("tema", json!({}))),
            _ => { let k = known(); let n = p["frasi"].as_object().map_or(0, |o| o.iter().filter(|(s, v)| *v != "" && k.contains_key(*s)).count()); out.push(one("lingua", json!({ "codice": p["codice"], "frasi": n, "su": k.len() }))); }
        }
    }
    out
}
/// Where the pictures of a catalogue may come from.
fn pictures(p: &Value) -> Vec<String> { host(p).into_iter().chain(p["copertine"].as_array().into_iter().flatten().filter_map(|h| h.as_str().map(String::from))).collect() }

fn may(e: &Value, id: &str) -> bool { e["permessi"].as_array().is_some_and(|l| l.iter().any(|x| x == id)) }

fn shown(e: &Value) -> Value {
    let v = &e["contenuto"];
    let mut l = wishes(v);
    for w in &mut l { let id = word(w, "id").to_string(); w["dato"] = json!(may(e, &id)); if w["chiave"] == true { w["chiave_data"] = json!(!word(&e["chiavi"], &w["parte"].to_string()).is_empty()); } }
    json!({ "id": v["id"], "nome": v["nome"], "autore": v["autore"], "descrizione": v["descrizione"], "sito": v["sito"], "rilascio": v["rilascio"], "permessi": l })
}

// ---- what a person does with them ---------------------------------------------

pub fn list(c: &Connection) -> Res<Value> { Ok(json!({ "items": all(c)?.values().map(shown).collect::<Vec<_>>() })) }

/// What is in a file, before anything of it is kept. An extension already here passes on what was allowed to a part that has not changed.
pub fn look(c: &Connection, bytes: &[u8]) -> Res<Value> {
    let new = read(bytes)?;
    let old = all(c)?.remove(word(&new, "id"));
    let e = passed(&new, old.as_ref());
    let mut v = shown(&e);
    v["presente"] = json!(old.map(|o| json!({ "nome": o["contenuto"]["nome"], "rilascio": o["contenuto"]["rilascio"] })));
    Ok(v)
}
/// The permissions and the keys that go on: only where the part is the same to the letter, at the same place.
fn passed(new: &Value, old: Option<&Value>) -> Value {
    let (mut may, mut keys) = (vec![], Map::new());
    if let Some(o) = old {
        for w in wishes(new) {
            let i = w["parte"].as_u64().unwrap_or(0) as usize;
            if new["parti"][i] != o["contenuto"]["parti"][i] { continue; }
            if self::may(o, word(&w, "id")) { may.push(w["id"].clone()); }
            if let Some(k) = o["chiavi"].get(i.to_string()) { keys.insert(i.to_string(), k.clone()); }
        }
    }
    json!({ "contenuto": new, "permessi": may, "chiavi": keys })
}

/// Keeps the extension with what was allowed, and nothing more.
pub fn install(c: &Connection, b: &Value) -> Res<Value> {
    let new = read(word(b, "file").as_bytes())?;
    let id = word(&new, "id").to_string();
    let mut m = all(c)?;
    if !m.contains_key(&id) && m.len() >= MOST { return Err(Error::new(422, "Troppe estensioni: eliminane una prima di aggiungerne altre.")); }
    // two catalogues with one name could not be told apart in what they give
    for (o, e) in &m { for p in e["contenuto"]["parti"].as_array().into_iter().flatten().filter(|p| p["tipo"] == "catalogo" && *o != id) {
        if new["parti"].as_array().into_iter().flatten().any(|n| n["tipo"] == "catalogo" && n["nome"] == p["nome"]) { return Err(Error::new(409, "Un’altra estensione ha già un catalogo con questo nome.")); }
    } }
    let mut e = passed(&new, m.get(&id));
    e["permessi"] = json!([]);
    m.insert(id.clone(), e);
    grant(&mut m, &id, &b["permessi"]);
    save(c, &m)?;
    Ok(shown(&m[&id]))
}
fn grant(m: &mut Map<String, Value>, id: &str, asked: &Value) {
    let Some(e) = m.get(id) else { return };
    let l: Vec<Value> = wishes(&e["contenuto"]).into_iter().map(|w| w["id"].clone()).filter(|w| asked.as_array().is_some_and(|a| a.contains(w))).collect();
    // the page has one look at a time: the last allowed takes the place of the others
    let mut look = false;
    let l: Vec<Value> = l.into_iter().filter(|w| !w.as_str().unwrap_or("").starts_with("tema:") || !std::mem::replace(&mut look, true)).collect();
    if look { for (k, o) in m.iter_mut() { if k != id { if let Some(a) = o["permessi"].as_array_mut() { a.retain(|w| !w.as_str().unwrap_or("").starts_with("tema:")); } } } }
    m[id]["permessi"] = json!(l);
}
/// The interface does not stay in a language that is no longer here.
fn save(c: &Connection, m: &Map<String, Value>) -> Res<()> {
    keep(c, m)?;
    let l = db::setting(c, "lingua")?.unwrap_or_default();
    if !l.is_empty() && !language(c, &l)? { db::set_setting(c, "lingua", "en")?; }
    Ok(())
}
/// The permissions as they are now wanted, and the key of a catalogue. A key left out stays; an empty one goes away.
pub fn change(c: &Connection, id: &str, b: &Value) -> Res<Value> {
    let mut m = all(c)?;
    if !m.contains_key(id) { return Err(gone()); }
    if b["permessi"].is_array() { grant(&mut m, id, &b["permessi"]); }
    if let Some(k) = b["chiave"].as_str().map(text::trim) {
        let i = b["parte"].as_u64().unwrap_or(99).to_string();
        if m[id]["contenuto"]["parti"][i.parse::<usize>().unwrap_or(99)]["chiave"].is_null() || k.len() > 500 || !k.bytes().all(|b| (0x21..0x7f).contains(&b)) { return Err(Error::new(422, "Valore non valido.").with(json!({ "field": "chiave" }))); }
        if k.is_empty() { if let Some(o) = m[id]["chiavi"].as_object_mut() { o.remove(&i); } } else { m[id]["chiavi"][&i] = json!(k); }
    }
    save(c, &m)?;
    Ok(shown(&m[id]))
}
pub fn delete(c: &Connection, id: &str) -> Res<()> {
    let mut m = all(c)?;
    if m.remove(id).is_none() { return Err(gone()); }
    save(c, &m)
}

/// The parts of one kind that may work, with the name by which they are chosen.
fn allowed(c: &Connection, kind: &str) -> Res<Vec<(String, usize, Value, Value)>> {
    let mut out = vec![];
    for (id, e) in all(c)? {
        for (i, p) in e["contenuto"]["parti"].as_array().into_iter().flatten().enumerate() { if may(&e, &format!("{kind}:{i}")) { out.push((id.clone(), i, p.clone(), e.clone())); } }
    }
    Ok(out)
}
fn chosen(c: &Connection, kind: &str, which: &str) -> Res<Value> {
    allowed(c, kind)?.into_iter().find(|(id, i, ..)| which == format!("{id}.{i}")).map(|x| x.2).ok_or_else(|| Error::new(404, "Questa estensione non c’è, o non ha il permesso."))
}
/// The ways in and out that can be chosen in the page of the files.
pub fn ways(c: &Connection) -> Res<Value> {
    let of = |kind| -> Res<Vec<Value>> { Ok(allowed(c, kind)?.into_iter().map(|(id, i, p, _)| json!({ "id": format!("{id}.{i}"), "nome": p["nome"], "file": p["estensione"] })).collect()) };
    Ok(json!({ "importazioni": of("importa")?, "esportazioni": of("esporta")? }))
}

// ---- languages and looks --------------------------------------------------------

/// Whether the interface can speak it.
pub fn language(c: &Connection, l: &str) -> Res<bool> { Ok(words::LANGS.contains(&l) || allowed(c, "lingua")?.iter().any(|x| x.2["codice"] == l)) }
/// The languages added, with their names.
pub fn languages(c: &Connection) -> Res<Vec<Value>> { Ok(allowed(c, "lingua")?.into_iter().filter(|x| !words::LANGS.contains(&x.2["codice"].as_str().unwrap_or_default())).map(|x| json!([x.2["codice"], x.2["nome"]])).collect()) }
/// The sentences of a language added; the ones it lacks are in English.
pub fn sentences(c: &Connection, l: &str) -> Res<HashMap<String, String>> {
    let mut all = known();
    if let Some(x) = allowed(c, "lingua")?.into_iter().find(|x| x.2["codice"] == l) {
        for (k, v) in x.2["frasi"].as_object().into_iter().flatten() { if let Some(s) = v.as_str().filter(|s| !s.is_empty()) { if let Some(w) = all.get_mut(k) { *w = s.into(); } } }
    }
    Ok(all)
}
/// The colours of the theme allowed, by the names the pages use: null when there is none.
pub fn colours(c: &Connection) -> Res<Value> {
    let Some(x) = allowed(c, "tema")?.into_iter().next() else { return Ok(Value::Null) };
    let of = |m: &str| COLOURS.iter().filter_map(|k| Some((k.1.to_string(), x.2[m][k.0].as_str()?.into()))).collect::<Map<String, Value>>();
    Ok(json!({ "chiaro": of("chiaro"), "scuro": of("scuro") }))
}

// ---- catalogues -------------------------------------------------------------------

/// A catalogue that may be asked. It is told the code of a book, and nothing else.
pub struct Source { pub name: String, id: String, part: Value, key: String, covers: bool }
pub fn sources(c: &Connection) -> Res<Vec<Source>> {
    Ok(allowed(c, "rete")?.into_iter().map(|(id, i, p, e)| Source { name: word(&p, "nome").into(), key: word(&e["chiavi"], &i.to_string()).into(), covers: may(&e, &format!("copertine:{i}")), id, part: p }).collect())
}
impl Source {
    pub fn ask(&self, web: &dyn scrape::Fetch, isbn: &str) -> Result<Option<scrape::Book>, String> {
        let p = &self.part;
        // a request with a key never goes on to another machine: without a key of its own it carries this one, which says nothing
        let value = format!("{}{}", word(&p["chiave"], "prefisso"), self.key);
        let key = if self.key.is_empty() { ("X-Requested-With", "PinakesDesktop") } else { (word(&p["chiave"], "intestazione"), value.as_str()) };
        let a = web.get(&word(p, "indirizzo").replace("{isbn}", isbn), Some(key))?;
        match a.status { 200 => {} 404 => return Ok(None), s => return Err(format!("HTTP {s}")) }
        let d: Value = serde_json::from_slice(&a.bytes).map_err(|e| e.to_string())?;
        let mut o = Map::new();
        for (k, path) in p["campi"].as_object().into_iter().flatten() {
            let l = at(&d, &format!("{}{}", word(p, "radice"), path.as_str().unwrap_or("")));
            let long = if k == "descrizione" { 20_000 } else { 1000 };
            let mut l: Vec<Value> = l.into_iter().filter_map(|v| match v { Value::String(s) => Some(json!(s.chars().take(long).collect::<String>())), Value::Number(n) => Some(json!(n.to_string())), _ => None }).take(50).collect();
            if l.is_empty() { continue; }
            o.insert(k.clone(), if ["autori", "curatori", "traduttore", "illustratore", "argomenti"].contains(&k.as_str()) { json!(l) } else { l.remove(0) });
        }
        let mut b = scrape::custom_book(&Value::Object(o), word(p, "indirizzo"));
        if let Some(b) = &mut b {
            let from = pictures(p);
            let good = b.remove("copertina_url").filter(|_| self.covers).and_then(|u| url::Url::parse(u.as_str()?).ok()).filter(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| from.iter().any(|x| x == h)));
            // it is downloaded later, by who knows nothing of extensions: the machines it may come from go with it
            if let Some(mut u) = good { u.set_fragment(Some(&format!("{}{}", scrape::ALONE, from.join(",")))); b.insert("copertina_url".into(), json!(u.as_str())); }
        }
        Ok(b.filter(|b| b.contains_key("titolo")))
    }
}
/// The values at a path: "/authors/*/name" is the name of each author, and a list at the end is all of it.
fn at<'a>(d: &'a Value, path: &str) -> Vec<&'a Value> {
    let mut l = vec![d];
    for step in path.split('/').skip(1) {
        let step = step.replace("~1", "/").replace("~0", "~");
        l = l.into_iter().flat_map(|v| -> Vec<&Value> { match v {
            Value::Array(a) if step == "*" => a.iter().take(200).collect(),
            Value::Array(a) => step.parse::<usize>().ok().and_then(|i| a.get(i)).into_iter().collect(),
            Value::Object(o) => o.get(&step).into_iter().collect(),
            _ => vec![],
        } }).take(200).collect();
    }
    l.into_iter().flat_map(|v| match v { Value::Array(a) => a.iter().take(200).collect(), v => vec![v] }).collect()
}
/// What a catalogue answers for one code: for who writes the extension, and for who wants to know whether it works.
pub fn attempt(app: &crate::App, web: &dyn scrape::Fetch, id: &str, b: &Value) -> Res<Value> {
    let code = crate::isbn::typed(word(b, "isbn")).and_then(|i| crate::isbn::variants(&i).1).ok_or_else(|| Error::new(422, "Formato ISBN non valido.").with(json!({ "field": "isbn" })))?;
    let l = sources(&app.db())?;
    let mine: Vec<&Source> = l.iter().filter(|s| s.id == id).collect();
    if mine.is_empty() { return Err(Error::new(404, "Questa estensione non c’è, o non ha il permesso.")); }
    Ok(json!({ "items": mine.iter().map(|s| match s.ask(web, &code) {
        Ok(Some(b)) => json!({ "nome": s.name, "stato": "ok", "titolo": b.get("titolo"), "campi": b.keys().collect::<Vec<_>>() }),
        Ok(None) => json!({ "nome": s.name, "stato": "sconosciuto" }),
        // what the network says of itself could hold the key
        Err(_) => json!({ "nome": s.name, "stato": "muto" }),
    }).collect::<Vec<_>>() }))
}

// ---- in and out ---------------------------------------------------------------------

pub fn way(c: &Connection, which: &str) -> Res<Value> { chosen(c, "importa", which) }
fn same(a: &str, b: &str) -> bool { text::trim(a).to_lowercase() == text::trim(b).to_lowercase() }
/// Whether these are the names of the columns it knows: one with a title or a code is enough.
pub fn reads(p: &Value, head: &[String]) -> bool {
    p["colonne"].as_object().into_iter().flatten().any(|(h, k)| CODED.iter().any(|x| k == x) && head.iter().any(|y| same(y, h)))
}
/// A table with the columns of another program becomes one with ours; the columns it does not name are left out.
pub(crate) fn turn(p: &Value, (head, rows): exchange::Table) -> Res<exchange::Table> {
    let cols: Vec<(usize, &str)> = p["colonne"].as_object().into_iter().flatten().filter_map(|(h, k)| Some((head.iter().position(|x| same(x, h))?, k.as_str()?))).collect();
    if cols.is_empty() { return Err(Error::new(422, "Il file non ha le colonne che questa estensione legge.").with(json!({ "colonne": p["colonne"].as_object().map(|o| o.keys().collect::<Vec<_>>()) }))); }
    let fixed: Vec<(&str, &str)> = p["fissi"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.as_str(), v.as_str()?))).collect();
    let rows = rows.into_iter().map(|(n, r)| (n, r.map(|r| {
        let mut out: Vec<String> = cols.iter().map(|(i, k)| {
            let v = r.get(*i).map_or("", |s| s.as_str());
            p["valori"][k].as_object().and_then(|m| m.iter().find(|(from, _)| same(from, v))).and_then(|(_, to)| to.as_str()).unwrap_or(v).to_string()
        }).collect();
        // an empty row stays empty
        if out.iter().any(|x| !x.trim().is_empty()) { out.extend(fixed.iter().map(|(_, v)| v.to_string())); }
        out
    }))).collect();
    Ok((cols.iter().map(|(_, k)| k.to_string()).chain(fixed.iter().map(|(k, _)| k.to_string())).collect(), rows))
}

fn told(b: &Value, k: &str, n: usize, join: &str) -> String {
    let txt = |k: &str| match &b[k] { Value::Null => String::new(), Value::String(s) => s.clone(), v => v.to_string() };
    let by = |role: &str| b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == role).filter_map(|a| a["nome"].as_str()).collect::<Vec<_>>();
    match k {
        "numero" => n.to_string(),
        "autori" => by("principale").into_iter().chain(by("co-autore")).collect::<Vec<_>>().join(join),
        "primo_autore" => by("principale").first().map(|s| s.to_string()).unwrap_or_default(),
        "traduttori" => by("traduttore").join(join), "illustratori" => by("illustratore").join(join), "curatori" => by("curatore").join(join),
        "editore" => b["editori"].as_array().into_iter().flatten().filter_map(|e| e["nome"].as_str()).collect::<Vec<_>>().join(join),
        "isbn" => Some(txt("isbn13")).filter(|s| !s.is_empty()).unwrap_or_else(|| txt("isbn10")),
        "anno" => txt("anno_pubblicazione"), "luogo" => txt("luogo_pubblicazione"), "pagine" => txt("numero_pagine"), "dewey" => txt("classificazione_dewey"),
        "tipo" => txt("tipo_media"), "valore" => txt("value"), "voto" => txt("rating"), "recensione" => txt("review"),
        "lingua" => b["lingua"].as_str().unwrap_or("").split(", ").map(lang::english).collect::<Vec<_>>().join(join),
        k => txt(k),
    }
}
/// A text that a spreadsheet does not take for a calculation, even when it passes over what comes before.
fn plain(s: &str, over: &[char]) -> String {
    if s.starts_with(['\t', '\r', '\n']) || s.trim_start_matches(|c: char| c.is_whitespace() || over.contains(&c)).starts_with(SUM) { format!("'{s}") } else { s.into() }
}
/// A value never ends the piece it stands in.
fn safe(s: &str, how: &str) -> String {
    match how {
        "xml" => html_escape::encode_quoted_attribute(&s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>()).into_owned(),
        "json" => { let q = Value::from(s).to_string(); q[1..q.len() - 1].into() }
        "csv" => plain(s, &[]).replace('"', "\"\""),
        "tsv" => plain(&s.replace(['\t', '\n', '\r'], " "), &['"']),
        "bibtex" => { let mut o = String::new(); for c in s.chars() { match c { '\\' => o += "\\textbackslash{}", '{' | '}' | '&' | '%' | '$' | '#' | '_' => { o.push('\\'); o.push(c); } '~' => o += "\\textasciitilde{}", '^' => o += "\\textasciicircum{}", '\n' | '\r' => o.push(' '), c => o.push(c) } } o }
        _ => s.into(),
    }
}
/// The items written as the extension says: a line with a blank that has nothing to put in it is left out.
pub fn write(c: &Connection, r: &crate::Req) -> Res<crate::Reply> {
    let p = chosen(c, "esporta", r.q("estensione"))?;
    let wanted = r.q("desiderata") == "1" || r.q("con_desiderata") == "1";
    let kind = word(&p, "estensione");
    let (how, join) = (if ["csv", "tsv"].contains(&kind) { kind } else { word(&p, "protezione") }, p["unione"].as_str().unwrap_or("; "));
    let list = crate::catalog::list(c, r, true)?;
    let mut out = String::from(word(&p, "inizio"));
    for (n, b) in list["items"].as_array().into_iter().flatten().filter(|b| wanted || b["is_desiderata"] != 1).enumerate() {
        if n > 0 { out += word(&p, "tra"); }
        for l in p["righe"].as_array().into_iter().flatten().filter_map(|l| l.as_str()) {
            let v: HashMap<&str, String> = blanks(l).into_iter().map(|k| (k, safe(&told(b, k, n + 1, join), how))).collect();
            if v.values().any(|s| s.is_empty()) { continue; }
            // in one go: what is put in is not read again
            out += &re!(r"%([a-z0-9_]*)%").replace_all(l, |m: &regex::Captures| if m[1].is_empty() { "%".to_string() } else { v[&m[1]].clone() });
        }
    }
    out += word(&p, "fine");
    let mime = match word(&p, "estensione") { "json" => "application/json", "xml" => "application/xml", "csv" => "text/csv; charset=utf-8", _ => "text/plain; charset=utf-8" };
    Ok(crate::Reply::File { name: format!("pinakes_{}.{}", crate::catalog::today(), word(&p, "estensione")), mime: mime.into(), bytes: out.into_bytes() })
}
