//! Periodicals: mastheads, their years and issues, the subscriptions, and the articles described one by one.
//! The model is that of the Emeroteca plugin of Pinakes, for one person at home.
use crate::{archives, catalog::{self, rows}, copies, emeroteca_io as io, pictures, routes::{drop_covers, tx}, search, text, App, Error, Reply, Req, Res};
use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

const LONG: usize = 100_000;
/// The most issues made at once: a daily has 366 in a year.
const MANY: usize = 400;
/// A subscription about to end is told this many days before.
const SOON: i64 = 30;
pub(crate) const FREQUENCY: &[&str] = &["quotidiano", "settimanale", "quindicinale", "mensile", "bimestrale", "trimestrale", "semestrale", "annuale", "irregolare"];
const STATES: &[&str] = &["posseduto", "atteso", "mancante", "reclamato", "prestato", "smarrito", "scartato"];
const ROLES: [&str; 5] = ["principale", "co-autore", "traduttore", "illustratore", "curatore"];

/// `One`: never empty, the first is what it is when nothing is said. `Word`: empty, but never missing. `Up`: another of the same table, never in a ring.
enum Is { Text(usize), Word(usize), Number(i64, i64), One(&'static [&'static str]), Maybe(&'static [&'static str]), Yes(i64), Day, Money, Lang, Link, Other(&'static str), Up, Issn, Doi, Code, Dewey, Pages }
use Is::*;
pub(crate) struct Kind { table: &'static str, name: &'static str, fields: &'static [(&'static str, Is)] }

pub(crate) const MASTHEAD: Kind = Kind { table: "emeroteca_testate", name: "titolo", fields: &[
    ("titolo", Text(500)), ("sottotitolo", Text(500)), ("issn", Issn), ("e_issn", Issn), ("issn_l", Issn), ("codice_base", Code), ("tipo", One(&["rivista", "giornale", "magazine", "bollettino", "fanzine"])), ("periodicita", Maybe(FREQUENCY)),
    ("stato", One(&["attiva", "chiusa", "dismessa"])), ("lingua", Lang), ("luogo", Text(255)), ("direttore", Text(500)), ("crediti", Text(LONG)), ("registrazione", Text(255)), ("anno_inizio", Number(1400, 2200)), ("anno_fine", Number(1400, 2200)),
    ("precedente_id", Up), ("supplemento_di", Up), ("genere_id", Other("generi")), ("classificazione_dewey", Dewey), ("parole_chiave", Text(2000)), ("descrizione", Text(LONG)), ("sito_web", Link), ("posizione_id", Other("posizioni")), ("prezzo_copertina", Money), ("note_private", Text(LONG)),
] };
pub(crate) const YEAR: Kind = Kind { table: "emeroteca_annate", name: "anno", fields: &[
    ("anno", Number(1400, 2200)), ("volume", Word(50)), ("serie", Text(100)), ("rilegata", Yes(0)), ("posizione_id", Other("posizioni")), ("consistenza", Text(500)), ("note_private", Text(LONG)),
] };
pub(crate) const ISSUE: Kind = Kind { table: "emeroteca_fascicoli", name: "annata_id", fields: &[
    ("annata_id", Other("emeroteca_annate")), ("numero", Word(50)), ("progressivo", Number(0, 9_999_999)), ("titolo", Text(500)), ("tipo", One(&["normale", "doppio", "speciale", "supplemento"])), ("supplementi", Text(1000)), ("data_copertina", Text(100)), ("data_pubblicazione", Day),
    ("pagine", Number(1, 32767)), ("codice", Code), ("inventario", Text(100)), ("stato", One(STATES)), ("condizione", Maybe(&["buono", "discreto", "danneggiato", "in_restauro"])), ("acquisizione", Maybe(&["abbonamento", "acquisto", "dono", "scambio"])), ("prezzo", Money),
    ("posizione_id", Other("posizioni")), ("prestato_a", Text(255)), ("note_private", Text(LONG)),
] };
const SUBSCRIPTION: Kind = Kind { table: "emeroteca_abbonamenti", name: "fornitore", fields: &[
    ("testata_id", Other("emeroteca_testate")), ("fornitore", Text(255)), ("costo", Money), ("inizio", Day), ("scadenza", Day), ("automatico", Yes(0)), ("attivo", Yes(1)), ("note_private", Text(LONG)),
] };
pub(crate) const ARTICLE: Kind = Kind { table: "emeroteca_articoli", name: "titolo", fields: &[
    ("titolo", Text(500)), ("sottotitolo", Text(500)), ("tipo", One(&["articolo", "editoriale", "recensione", "intervista", "dossier", "rubrica"])), ("testata_id", Other("emeroteca_testate")), ("fascicolo_id", Other("emeroteca_fascicoli")),
    ("contenitore", Text(255)), ("issn", Issn), ("anno", Number(1, 9999)), ("data", Text(100)), ("volume", Text(50)), ("numero", Text(50)), ("pagine", Pages), ("lingua", Lang), ("doi", Doi), ("url", Link), ("parole_chiave", Text(2000)), ("abstract", Text(LONG)), ("note_private", Text(LONG)),
] };

fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
pub(crate) fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }
pub(crate) fn int(i: i64) -> Sql { Sql::Integer(i) }
fn num(s: &str) -> Res<i64> { s.parse().map_err(|_| gone()) }
fn txt(s: &str) -> Sql { Sql::Text(s.into()) }
fn one(c: &Connection, sql: &str, p: &[Sql]) -> Res<Option<i64>> { Ok(c.query_row(sql, params_from_iter(p), |r| r.get::<_, Option<i64>>(0)).optional()?.flatten()) }
/// A number of something is sent as it is; everything else as the words in it.
fn said(v: &Value) -> String { match v { Value::String(s) => text::trim(s).to_string(), Value::Number(n) => n.to_string(), Value::Bool(b) => i32::from(*b).to_string(), _ => String::new() } }

// ---- codes -------------------------------------------------------------------

fn issn_end(seven: &str) -> char {
    let n = seven.bytes().zip((2..=8).rev()).map(|(b, w)| u32::from(b - b'0') * w).sum::<u32>();
    match (11 - n % 11) % 11 { 10 => 'X', d => char::from(b'0' + d as u8) }
}
/// "1234567x" -> "1234-567X", when its last figure is right.
pub fn issn(s: &str) -> Option<String> {
    let m = re!(r"\A(?i:issn(?:-l)?:?\s*)?([0-9]{4})[\s\-–]?([0-9]{3})([0-9Xx])\z").captures(text::trim(s))?;
    let seven = format!("{}{}", &m[1], &m[2]);
    m[3].eq_ignore_ascii_case(&issn_end(&seven).to_string()).then(|| format!("{}-{}{}", &m[1], &m[2], m[3].to_uppercase()))
}
/// Thirteen figures, the last one right. Anything else is no barcode: a letter has no weight in the sum, and half a letter cannot be cut.
fn ean_ok(s: &str) -> bool { s.as_bytes().get(..13).is_some_and(|d| d.iter().all(u8::is_ascii_digit) && d.iter().enumerate().map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 }).sum::<u32>() % 10 == 0) }
/// The barcode the ISSN has when no issue is told by it.
fn ean_of(issn: &str) -> String {
    let twelve = format!("977{}00", issn.chars().filter(char::is_ascii_digit).take(7).collect::<String>());
    let n = twelve.bytes().enumerate().map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 }).sum::<u32>();
    format!("{twelve}{}", (10 - n % 10) % 10)
}
/// The ISSN in the barcode of a magazine.
fn issn_in(code: &str) -> Option<String> {
    let seven = code.strip_prefix("977").filter(|_| ean_ok(code))?.get(..7)?;
    Some(format!("{}-{}{}", &seven[..4], &seven[4..], issn_end(seven)))
}
fn doi(s: &str) -> Option<String> {
    let s = re!(r"(?i)\A(?:https?://(?:dx\.)?doi\.org/|doi:\s*)").replace(s, "").to_lowercase();
    re!(r"\A10\.\d{4,9}/\S+\z").is_match(&s).then_some(s)
}

// ---- writing -----------------------------------------------------------------

fn value(c: &Connection, k: &Kind, id: Option<i64>, name: &str, is: &Is, v: &Value) -> Res<Sql> {
    let s = said(v);
    let no = || bad("Valore non valido.", name);
    match is {
        Yes(d) => return Ok(int(if s.is_empty() && v.is_null() { *d } else { i64::from(s == "1") })),
        One(l) if s.is_empty() => return Ok(txt(l[0])),
        Word(_) if s.is_empty() => return Ok(txt("")),
        _ if s.is_empty() => return Ok(Sql::Null),
        _ => {}
    }
    Ok(match is {
        Text(most) | Word(most) => { if s.chars().count() > *most { return Err(bad("Il testo è troppo lungo.", name)); } Sql::Text(s) }
        Number(a, b) => int(s.parse::<i64>().ok().filter(|n| (*a..=*b).contains(n)).ok_or_else(no)?),
        One(l) | Maybe(l) => txt(l.iter().find(|x| **x == s).ok_or_else(no)?),
        Day => Sql::Text(Some(s).filter(|s| catalog::is_date(s)).ok_or_else(|| bad("Data non valida.", name))?),
        Money => Sql::Real(catalog::price(&s).map_err(|e| bad(&e.msg, name))?.filter(|n| *n < 1e8).ok_or_else(no)?),
        Lang => { let l = crate::lang::normalize(&s); if l.chars().count() > 200 { return Err(bad("Il testo è troppo lungo.", name)); } Sql::Text(l) }
        Link => Sql::Text(Some(s).filter(|s| s.len() <= 2000 && url::Url::parse(s).is_ok_and(|u| ["http", "https"].contains(&u.scheme()))).ok_or_else(|| bad("Scrivi un indirizzo completo, che inizi con https://.", name))?),
        Other(t) => { let n: i64 = s.parse().map_err(|_| no())?; int(one(c, &format!("SELECT id FROM {t} WHERE id = ?"), &[int(n)])?.ok_or_else(no)?) }
        Up => {
            let n: i64 = s.parse().map_err(|_| no())?;
            one(c, &format!("SELECT id FROM {} WHERE id = ?", k.table), &[int(n)])?.ok_or_else(no)?;
            if id.is_some_and(|i| follows(c, name, n, i).unwrap_or(true)) { return Err(bad("Una testata non può essere collegata a sé stessa.", name)); }
            int(n)
        }
        Issn => Sql::Text(issn(&s).ok_or_else(|| bad("Codice ISSN non valido.", name))?),
        Doi => Sql::Text(doi(&s).ok_or_else(|| bad("Codice DOI non valido.", name))?),
        Code => {
            let d: String = s.chars().filter(|x| !x.is_whitespace() && !['-', '+'].contains(x)).collect();
            if !re!(r"\A[0-9]{8,18}\z").is_match(&d) || d.len() >= 13 && !ean_ok(&d) { return Err(bad("Codice a barre non valido.", name)); }
            Sql::Text(d)
        }
        Dewey => Sql::Text(Some(s).filter(|s| crate::dewey::is_valid(s)).ok_or_else(|| bad("Codice Dewey non valido.", name))?),
        // «pp. 12-15» is «12-15»
        Pages => { let p = re!(r"(?i)\A(?:pagg?|pp?)\.?\s*").replace(&s, "").to_string(); if p.chars().count() > 100 { return Err(bad("Il testo è troppo lungo.", name)); } Sql::Text(p) }
        Yes(_) => unreachable!(),
    })
}
/// Whether going back from `from` along `col` one meets `x`.
fn follows(c: &Connection, col: &str, from: i64, x: i64) -> Res<bool> {
    Ok(one(c, &format!("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.{col} FROM emeroteca_testate g JOIN t ON g.id = t.id WHERE g.{col} IS NOT NULL) SELECT 1 FROM t WHERE id = ?2"), &[int(from), int(x)])?.is_some())
}
fn row(c: &Connection, k: &Kind, id: i64) -> Res<Value> {
    let mut v = rows(c, &format!("SELECT * FROM {} WHERE id = ?", k.table), &[int(id)])?.pop().ok_or_else(gone)?;
    for x in ["cerca", "cerca_fold"] { v.as_object_mut().unwrap().remove(x); }
    Ok(v)
}

/// Writes the fields that are named. `more`: columns nobody types.
fn put(c: &Connection, k: &Kind, id: Option<i64>, b: &Value, more: &[(&'static str, i64)]) -> Res<i64> {
    let (mut cols, mut vals) = (vec![], vec![]);
    for (name, is) in k.fields {
        if let Some(v) = b.get(*name) { cols.push(*name); vals.push(value(c, k, id, name, is, v)?); }
    }
    for (n, v) in more { cols.push(*n); vals.push(int(*v)); }
    let must = cols.iter().position(|x| *x == k.name).map(|i| vals[i] == Sql::Null);
    if must == Some(true) || (must.is_none() && id.is_none()) { return Err(bad(match k.name { "titolo" => "Il titolo è obbligatorio.", "anno" => "L’anno è obbligatorio.", "fornitore" => "Il fornitore è obbligatorio.", _ => "Scegli un’annata." }, k.name)); }
    let r = match id {
        Some(_) if cols.is_empty() => Ok(0),
        Some(i) => { vals.push(int(i)); c.execute(&format!("UPDATE {} SET {} WHERE id = ?", k.table, cols.iter().map(|x| format!("{x} = ?")).collect::<Vec<_>>().join(", ")), params_from_iter(&vals)) }
        None => c.execute(&format!("INSERT INTO {} ({}) VALUES ({})", k.table, cols.join(", "), vec!["?"; cols.len()].join(", ")), params_from_iter(&vals)),
    };
    match r {
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE => return Err(if k.table == YEAR.table { Error::new(409, "Annata già presente.").with(json!({ "field": "anno" })) } else { Error::new(409, "Numero già presente nella stessa annata.").with(json!({ "field": "numero" })) }),
        r => r?,
    };
    Ok(id.unwrap_or_else(|| c.last_insert_rowid()))
}

fn lay(c: &Connection, table: &str, id: i64, sql: &str) -> Res<()> {
    let all = c.query_row(sql, [id], |r| (0..r.as_ref().column_count()).map(|i| Ok(match r.get::<_, Sql>(i)? { Sql::Text(s) => s, Sql::Integer(n) => n.to_string(), _ => String::new() })).collect::<Result<Vec<_>, _>>())?.join("\u{1f}");
    c.execute(&format!("UPDATE {table} SET cerca = ?, cerca_fold = ? WHERE id = ?"), params![all.to_lowercase(), text::fold(&all), id])?;
    Ok(())
}
/// Lays the words the search reads: nothing private, since who only looks searches here too.
fn index(c: &Connection, id: i64) -> Res<()> {
    lay(c, MASTHEAD.table, id, "SELECT titolo, sottotitolo, issn, replace(issn, '-', ''), e_issn, replace(e_issn, '-', ''), issn_l, codice_base, luogo, direttore, crediti, parole_chiave, descrizione, classificazione_dewey, (SELECT nome FROM generi WHERE id = t.genere_id), \
        (SELECT group_concat(nome, char(31)) FROM editori e JOIN emeroteca_testate_editori j ON j.editore_id = e.id WHERE j.testata_id = t.id), (SELECT group_concat(f.titolo, char(31)) FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = t.id) FROM emeroteca_testate t WHERE id = ?")
}
fn index_article(c: &Connection, id: i64) -> Res<()> {
    lay(c, ARTICLE.table, id, "SELECT titolo, sottotitolo, contenitore, issn, parole_chiave, abstract, doi, (SELECT titolo FROM emeroteca_testate WHERE id = x.testata_id), \
        (SELECT group_concat(nome || ' ' || coalesce(pseudonimo, ''), char(31)) FROM autori a JOIN emeroteca_articoli_autori j ON j.autore_id = a.id WHERE j.articolo_id = x.id) FROM emeroteca_articoli x WHERE id = ?")
}
/// All of them again, after a file has come in from outside.
pub(crate) fn index_all(c: &Connection) -> Res<()> {
    let all = |t: &str| -> Res<Vec<i64>> { Ok(c.prepare(&format!("SELECT id FROM {t}"))?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?) };
    for i in all(MASTHEAD.table)? { index(c, i)?; }
    for i in all(ARTICLE.table)? { index_article(c, i)?; }
    Ok(())
}
fn ids(c: &Connection, sql: &str, id: i64) -> Res<Vec<i64>> { Ok(c.prepare(sql)?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?) }

/// What is here of a person, a publisher or a genre.
fn of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "authors" => "SELECT articolo_id FROM emeroteca_articoli_autori WHERE autore_id = ?1",
        "publishers" => "SELECT testata_id FROM emeroteca_testate_editori WHERE editore_id = ?1",
        "genres" => "WITH RECURSIVE s(id) AS (SELECT ?1 UNION SELECT g.id FROM generi g JOIN s ON g.parent_id = s.id) SELECT id FROM emeroteca_testate WHERE genere_id IN (SELECT id FROM s)",
        _ => return None,
    })
}
/// A name changed, or two became one: the words of what stands under it are laid again.
pub(crate) fn touched(c: &Connection, kind: &str, id: i64) -> Res<()> {
    let Some(sql) = of(kind) else { return Ok(()) };
    for i in ids(c, sql, id)? { if kind == "authors" { index_article(c, i)? } else { index(c, i)? } }
    Ok(())
}
/// How many articles or mastheads would lose this name.
pub(crate) fn used(c: &Connection, kind: &str, id: i64) -> Res<usize> { of(kind).map_or(Ok(0), |sql| Ok(ids(c, sql, id)?.len())) }
/// Moves what is of `o` to `keep`, when two names become one.
pub(crate) fn repoint(c: &Connection, kind: &str, keep: i64, o: i64) -> Res<()> {
    match kind {
        "authors" => c.execute("UPDATE OR IGNORE emeroteca_articoli_autori SET autore_id = ? WHERE autore_id = ?", [keep, o])?,
        "publishers" => c.execute("UPDATE OR IGNORE emeroteca_testate_editori SET editore_id = ? WHERE editore_id = ?", [keep, o])?,
        "genres" => c.execute("UPDATE emeroteca_testate SET genere_id = ? WHERE genere_id = ?", [keep, o])?,
        _ => 0,
    };
    Ok(())
}

// ---- mastheads ---------------------------------------------------------------

const HOME: &str = "('posseduto', 'prestato')";
/// An issue that should be here and is not: said to be missing, or its day is past.
const LATE: &str = "(f.stato = 'atteso' AND coalesce(f.data_pubblicazione, a.anno || '-12-31') < date('now', 'localtime'))";
fn gap() -> String { format!("(f.stato IN ('mancante', 'smarrito', 'reclamato') OR {LATE})") }
/// The same two for a day that is given (`?1`), for who must not ask the clock: what is missing, and what is late.
pub(crate) fn gap_on() -> (String, String) { let late = LATE.replace("date('now', 'localtime')", "?1"); debug_assert!(late.contains("?1")); (gap().replace(LATE, &late), late) }

fn publishers(c: &Connection, id: i64) -> Res<Vec<Value>> { rows(c, "SELECT e.id, e.nome FROM emeroteca_testate_editori j JOIN editori e ON e.id = j.editore_id WHERE j.testata_id = ? ORDER BY j.ordine, e.id", &[int(id)]) }

/// The words looked for, as conditions on `x.cerca`. The barcode of a magazine finds its masthead.
fn seek(q: &str, x: &str, w: &mut Vec<String>, p: &mut Vec<Sql>) {
    for t in search::terms(q).iter().take(search::MAX_TERMS) {
        if t.exact { w.push(format!("parola({x}.cerca, ?)")); p.push(Sql::Text(t.term.to_lowercase())); }
        else { w.push(format!("instr({x}.cerca_fold, ?) > 0")); p.push(Sql::Text(text::fold(&t.term))); }
    }
}
fn paged(r: &Req) -> (i64, i64) { (r.q("per").parse().unwrap_or(48).clamp(1, 500), r.q("page").parse().unwrap_or(1).clamp(1, 1_000_000)) }

fn mastheads(c: &Connection, r: &Req, all: bool) -> Res<Value> {
    let (mut w, mut p): (Vec<String>, Vec<Sql>) = (vec!["1".into()], vec![]);
    match issn_in(r.q("q")) {
        Some(i) => { w.push("(t.issn = ? OR t.codice_base = ?)".into()); p.extend([Sql::Text(i), txt(&r.q("q")[..13])]); }
        None => seek(r.q("q"), "t", &mut w, &mut p),
    }
    for (k, sql) in [("tipo", "t.tipo = ?"), ("stato", "t.stato = ?"), ("periodicita", "t.periodicita = ?"), ("lingua", "instr(', ' || t.lingua || ',', ', ' || ? || ',') > 0")] {
        if !r.q(k).is_empty() { w.push(sql.into()); p.push(txt(r.q(k))); }
    }
    for (k, sql) in [("editore", "t.id IN (SELECT testata_id FROM emeroteca_testate_editori WHERE editore_id = ?)"), ("genere", "t.genere_id IN (WITH RECURSIVE s(id) AS (SELECT ? UNION SELECT g.id FROM generi g JOIN s ON g.parent_id = s.id) SELECT id FROM s)")] {
        if !r.q(k).is_empty() { w.push(sql.into()); p.push(int(r.q(k).parse().unwrap_or(0))); }
    }
    let of = "FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = t.id";
    if r.q("mancano") == "1" { w.push(format!("EXISTS (SELECT 1 {of} AND {})", gap())); }
    let w = w.join(" AND ");
    let total = one(c, &format!("SELECT count(*) FROM emeroteca_testate t WHERE {w}"), &p)?.unwrap_or(0);
    let desc = if r.q("dir") == "desc" { "DESC" } else { "ASC" };
    let order = match r.q("sort") { "anno" => format!("t.anno_inizio IS NULL, t.anno_inizio {desc},"), "fascicoli" => "fascicoli DESC,".into(), "recenti" => "t.id DESC,".into(), _ => String::new() };
    let (per, page) = paged(r);
    let limit = if all { String::new() } else { format!("LIMIT {per} OFFSET {}", (page - 1) * per) };
    let mut v = rows(c, &format!("SELECT t.id, t.titolo, t.sottotitolo, t.tipo, t.periodicita, t.stato, t.lingua, t.issn, t.anno_inizio, t.anno_fine, \
        coalesce(t.logo, (SELECT f.copertina {of} AND f.copertina IS NOT NULL ORDER BY a.anno DESC, f.data_pubblicazione DESC, f.id DESC LIMIT 1)) AS immagine, \
        (SELECT count(*) {of} AND f.stato IN {HOME}) AS fascicoli, (SELECT count(*) {of} AND {}) AS mancano, (SELECT count(*) FROM emeroteca_articoli x WHERE x.testata_id = t.id) AS articoli \
        FROM emeroteca_testate t WHERE {w} ORDER BY {order} in_ordine(t.titolo), t.id {limit}", gap()), &p)?;
    for x in &mut v { x["editori"] = json!(publishers(c, x["id"].as_i64().unwrap_or(0))?); }
    Ok(json!({ "items": v, "total": total, "page": page, "per": per }))
}

/// The numbers at the top of the pages, and what the filters may choose among.
fn summary(c: &Connection) -> Res<Value> {
    let n = |sql: &str| one(c, sql, &[]).map(|n| n.unwrap_or(0));
    let all = "FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE";
    let mut langs: Vec<String> = rows(c, "SELECT DISTINCT lingua FROM emeroteca_testate WHERE lingua IS NOT NULL", &[])?.iter().flat_map(|x| x["lingua"].as_str().unwrap_or("").split(", ").map(String::from).collect::<Vec<_>>()).collect();
    langs.sort();
    langs.dedup();
    Ok(json!({
        "testate": n("SELECT count(*) FROM emeroteca_testate")?, "fascicoli": n(&format!("SELECT count(*) {all} f.stato IN {HOME}"))?, "mancano": n(&format!("SELECT count(*) {all} {}", gap()))?, "articoli": n("SELECT count(*) FROM emeroteca_articoli")?,
        "abbonamenti": { "tutti": n("SELECT count(*) FROM emeroteca_abbonamenti")?, "in_scadenza": ending(c)? }, "lingue": langs,
        "tipi": rows(c, "SELECT tipo AS id, count(*) AS n FROM emeroteca_testate GROUP BY tipo ORDER BY n DESC, tipo", &[])?,
        "editori": rows(c, "SELECT e.id, e.nome, count(*) AS n FROM editori e JOIN emeroteca_testate_editori j ON j.editore_id = e.id GROUP BY e.id ORDER BY in_ordine(e.nome)", &[])?,
        "generi": rows(c, "SELECT DISTINCT g.id, g.nome FROM generi g JOIN emeroteca_testate t ON t.genere_id = g.id ORDER BY in_ordine(g.nome)", &[])?,
    }))
}
/// What everybody may see of this part.
pub fn count(c: &Connection) -> Res<i64> { Ok(one(c, "SELECT (SELECT count(*) FROM emeroteca_testate) + (SELECT count(*) FROM emeroteca_articoli)", &[])?.unwrap_or(0)) }

fn masthead(c: &Connection, id: i64) -> Res<Value> {
    let mut v = row(c, &MASTHEAD, id)?;
    let named = |sql: &str, x: &Value| -> Res<Value> { Ok(match x.as_i64() { Some(i) => json!(rows(c, sql, &[int(i)])?.pop()), None => Value::Null }) };
    v["editori"] = json!(publishers(c, id)?);
    v["genere"] = named("SELECT id, nome FROM generi WHERE id = ?", &v["genere_id"])?["nome"].take();
    v["posizione"] = named("SELECT percorso FROM posizioni WHERE id = ?", &v["posizione_id"])?["percorso"].take();
    v["precedente"] = named("SELECT id, titolo, anno_inizio, anno_fine FROM emeroteca_testate WHERE id = ?", &v["precedente_id"])?;
    v["madre"] = named("SELECT id, titolo FROM emeroteca_testate WHERE id = ?", &v["supplemento_di"])?;
    v["seguenti"] = json!(rows(c, "SELECT id, titolo, anno_inizio, anno_fine FROM emeroteca_testate WHERE precedente_id = ? ORDER BY anno_inizio, id", &[int(id)])?);
    v["figlie"] = json!(rows(c, "SELECT id, titolo FROM emeroteca_testate WHERE supplemento_di = ? ORDER BY in_ordine(titolo)", &[int(id)])?);
    v["abbonamenti"] = subscriptions(c, Some(id))?["items"].take();
    v["articoli"] = json!(one(c, "SELECT count(*) FROM emeroteca_articoli WHERE testata_id = ?", &[int(id)])?);
    let mut years = rows(c, &format!("SELECT a.*, p.percorso AS posizione, (SELECT count(*) FROM emeroteca_fascicoli f WHERE f.annata_id = a.id) AS tutti, (SELECT count(*) FROM emeroteca_fascicoli f WHERE f.annata_id = a.id AND f.stato IN {HOME}) AS fascicoli, \
        (SELECT count(*) FROM emeroteca_fascicoli f WHERE f.annata_id = a.id AND {}) AS mancano FROM emeroteca_annate a LEFT JOIN posizioni p ON p.id = a.posizione_id WHERE a.testata_id = ? ORDER BY a.anno DESC, length(a.volume) DESC, a.volume DESC", gap()), &[int(id)])?;
    let mut known: std::collections::HashMap<i64, Vec<(String, bool)>> = Default::default();
    for x in rows(c, &format!("SELECT f.annata_id, f.numero, f.stato IN {HOME} AS qui FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = ? AND (f.stato IN {HOME} OR {}) ORDER BY {ORDER}", gap()), &[int(id)])? {
        known.entry(x["annata_id"].as_i64().unwrap_or(0)).or_default().push((x["numero"].as_str().unwrap_or("").into(), x["qui"] == 1));
    }
    for y in &mut years { y["possiede"] = json!(holdings(known.get(&y["id"].as_i64().unwrap_or(0)).map_or(&[][..], |l| l))); }
    for k in ["fascicoli", "mancano", "tutti"] { v[k] = json!(years.iter().filter_map(|y| y[k].as_i64()).sum::<i64>()); }
    v["annate"] = json!(years);
    Ok(v)
}

/// "1-8, 10-12; lac. 9": what is here, then what is known to be missing.
pub fn holdings(l: &[(String, bool)]) -> String {
    let told = |here: bool| {
        let (mut nums, mut words): (Vec<i64>, Vec<String>) = (vec![], vec![]);
        for (n, _) in l.iter().filter(|x| x.1 == here) { match n.parse() { Ok(i) => nums.push(i), _ => words.push(if n.is_empty() { "s.n.".into() } else { n.clone() }) } }
        nums.sort();
        let mut out: Vec<(i64, i64)> = vec![];
        for n in nums { match out.last_mut() { Some(x) if x.1 + 1 == n => x.1 = n, _ => out.push((n, n)) } }
        words.dedup();
        out.into_iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).chain(words).collect::<Vec<_>>().join(", ")
    };
    [told(true), Some(told(false)).filter(|s| !s.is_empty()).map(|s| format!("lac. {s}")).unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ")
}

pub(crate) fn save_masthead(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| row(c, &MASTHEAD, i)).transpose()?;
    let id = put(c, &MASTHEAD, id, b, &[])?;
    let v = row(c, &MASTHEAD, id)?;
    if v["anno_fine"].as_i64().is_some_and(|z| v["anno_inizio"].as_i64().is_some_and(|a| z < a)) { return Err(bad("L’anno di fine non può precedere quello di inizio.", "anno_fine")); }
    for k in ["issn", "e_issn"] {
        let Some(i) = v[k].as_str() else { continue };
        if let Some(x) = rows(c, "SELECT id, titolo FROM emeroteca_testate WHERE (issn = ?1 OR e_issn = ?1) AND id <> ?2", &[txt(i), int(id)])?.pop() { return Err(Error::new(409, "Esiste già una testata con questo ISSN.").with(json!({ "field": k, "id": x["id"], "titolo": x["titolo"] }))); }
    }
    if let Some(l) = b["editori"].as_array() {
        c.execute("DELETE FROM emeroteca_testate_editori WHERE testata_id = ?", [id])?;
        for (n, x) in l.iter().take(20).enumerate() {
            if let Some(e) = catalog::id_or_name(c, if x["id"].is_i64() { &x["id"] } else { x }, "editori")? { c.execute("INSERT OR IGNORE INTO emeroteca_testate_editori (testata_id, editore_id, ordine) VALUES (?,?,?)", params![id, e, n as i64])?; }
        }
    }
    index(c, id)?;
    if old.is_some_and(|o| o["titolo"] != v["titolo"]) { for i in ids(c, "SELECT id FROM emeroteca_articoli WHERE testata_id = ?", id)? { index_article(c, i)?; } }
    Ok(id)
}

/// The files of the issues that `which` finds.
fn files_of(c: &Connection, which: &str, id: i64) -> Res<Vec<Value>> {
    Ok(rows(c, &format!("SELECT copertina, pdf FROM emeroteca_fascicoli WHERE {which}"), &[int(id)])?.into_iter().flat_map(|x| [x["copertina"].clone(), x["pdf"].clone()]).filter(|x| !x.is_null()).collect())
}
/// The articles of issues that go keep saying where they came out.
fn settle(c: &Connection, which: &str, id: i64) -> Res<()> {
    let f = |col: &str| format!("(SELECT {col} FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE f.id = emeroteca_articoli.fascicolo_id)");
    c.execute(&format!("UPDATE emeroteca_articoli SET anno = coalesce({}, anno), volume = coalesce(nullif({}, ''), volume), numero = coalesce(nullif({}, ''), numero), data = coalesce(data, {}) WHERE fascicolo_id IN (SELECT id FROM emeroteca_fascicoli WHERE {which})", f("a.anno"), f("a.volume"), f("f.numero"), f("coalesce(f.data_pubblicazione, f.data_copertina)")), [id])?;
    Ok(())
}
const OF_MASTHEAD: &str = "annata_id IN (SELECT id FROM emeroteca_annate WHERE testata_id = ?)";

fn delete_masthead(c: &Connection, id: i64) -> Res<Vec<Value>> {
    let v = row(c, &MASTHEAD, id)?;
    let mut files = files_of(c, OF_MASTHEAD, id)?;
    files.push(v["logo"].clone());
    settle(c, OF_MASTHEAD, id)?;
    let theirs = ids(c, "SELECT id FROM emeroteca_articoli WHERE testata_id = ?", id)?;
    c.execute("UPDATE emeroteca_articoli SET contenitore = ?, issn = coalesce(issn, ?) WHERE testata_id = ?", params![v["titolo"].as_str(), v["issn"].as_str(), id])?;
    c.execute("DELETE FROM emeroteca_testate WHERE id = ?", [id])?;
    theirs.into_iter().try_for_each(|i| index_article(c, i))?;
    Ok(files)
}

/// Everything of `o` goes to `keep`: no issue is lost, two of the same number both stay.
fn merge(c: &Connection, keep: i64, o: i64) -> Res<Vec<Value>> {
    let (k, x) = (row(c, &MASTHEAD, keep)?, row(c, &MASTHEAD, o)?);
    if keep == o { return Err(Error::new(422, "Scegli almeno due elementi da unire.")); }
    let mut left = vec![];
    c.execute("INSERT OR IGNORE INTO emeroteca_testate_editori (testata_id, editore_id, ordine) SELECT ?1, editore_id, ordine + 100 FROM emeroteca_testate_editori WHERE testata_id = ?2", [keep, o])?;
    for y in rows(c, "SELECT * FROM emeroteca_annate WHERE testata_id = ?", &[int(o)])? {
        let from = y["id"].as_i64().unwrap_or(0);
        let Some(to) = one(c, "SELECT id FROM emeroteca_annate WHERE testata_id = ? AND anno = ? AND volume = ?", &[int(keep), int(y["anno"].as_i64().unwrap_or(0)), txt(y["volume"].as_str().unwrap_or(""))])? else {
            c.execute("UPDATE emeroteca_annate SET testata_id = ? WHERE id = ?", [keep, from])?;
            continue;
        };
        c.execute(&format!("UPDATE emeroteca_annate SET rilegata = max(rilegata, ?1), serie = coalesce(serie, ?2), consistenza = coalesce(consistenza, ?3), posizione_id = coalesce(posizione_id, ?4), note_private = {} WHERE id = ?6", both("?5")),
            params![y["rilegata"].as_i64(), y["serie"].as_str(), y["consistenza"].as_str(), y["posizione_id"].as_i64(), y["note_private"].as_str(), to])?;
        for i in rows(c, "SELECT id, numero FROM emeroteca_fascicoli WHERE annata_id = ?", &[int(from)])? { bring(c, i["id"].as_i64().unwrap_or(0), i["numero"].as_str().unwrap_or(""), to)?; }
    }
    for t in ["emeroteca_abbonamenti", "emeroteca_articoli"] { c.execute(&format!("UPDATE {t} SET testata_id = ? WHERE testata_id = ?"), [keep, o])?; }
    for col in ["precedente_id", "supplemento_di"] {
        // what the one that goes came from, if the one that stays says nothing or named the one that goes
        if k[col].is_null() || k[col] == o { let up = x[col].as_i64().filter(|u| !follows(c, col, *u, keep).unwrap_or(true)); c.execute(&format!("UPDATE emeroteca_testate SET {col} = ? WHERE id = ?"), params![up, keep])?; }
        for i in ids(c, &format!("SELECT id FROM emeroteca_testate WHERE {col} = ?"), o)? { if i != keep { let ring = follows(c, col, keep, i)?; c.execute(&format!("UPDATE emeroteca_testate SET {col} = ? WHERE id = ?"), params![(!ring).then_some(keep), i])?; } }
    }
    if k["logo"].is_null() { c.execute("UPDATE emeroteca_testate SET logo = ? WHERE id = ?", params![x["logo"].as_str(), keep])?; } else { left.push(x["logo"].clone()); }
    c.execute(&format!("UPDATE emeroteca_testate SET note_private = {} WHERE id = ?1", both("(SELECT note_private FROM emeroteca_testate WHERE id = ?2)")), [keep, o])?;
    for (f, _) in MASTHEAD.fields.iter().filter(|f| !["titolo", "tipo", "stato", "precedente_id", "supplemento_di", "note_private"].contains(&f.0)) {
        c.execute(&format!("UPDATE emeroteca_testate SET {f} = coalesce({f}, (SELECT {f} FROM emeroteca_testate WHERE id = ?1)) WHERE id = ?2"), [o, keep])?;
    }
    // years that do not follow one another any more are not worth stopping for
    c.execute("UPDATE emeroteca_testate SET anno_fine = NULL WHERE id = ? AND anno_fine < anno_inizio", [keep])?;
    c.execute("DELETE FROM emeroteca_testate WHERE id = ?", [o])?;
    index(c, keep)?;
    for i in ids(c, "SELECT id FROM emeroteca_articoli WHERE testata_id = ?", keep)? { index_article(c, i)?; }
    Ok(left)
}
/// Two notes, one after the other; the same one once.
fn both(other: &str) -> String { format!("CASE WHEN note_private IS NULL OR note_private = {other} THEN {other} WHEN {other} IS NULL THEN note_private ELSE note_private || char(10) || {other} END") }

/// Brings an issue into the year `to`. Where the number is taken, a mere expectation gives way to what is really here; two real ones both stay.
fn bring(c: &Connection, id: i64, number: &str, to: i64) -> Res<()> {
    let bare = |i: i64| one(c, &format!("SELECT 1 FROM emeroteca_fascicoli f WHERE id = ? AND stato NOT IN {HOME} AND stato <> 'scartato' AND copertina IS NULL AND pdf IS NULL AND note_private IS NULL AND NOT EXISTS (SELECT 1 FROM emeroteca_articoli x WHERE x.fascicolo_id = f.id)"), &[int(i)]).map(|x| x.is_some());
    let taken = |n: &str| one(c, "SELECT id FROM emeroteca_fascicoli WHERE annata_id = ? AND numero = ? AND numero <> ''", &[int(to), txt(n)]);
    let mut n = number.to_string();
    if let Some(t) = taken(&n)? {
        if bare(id)? { c.execute("DELETE FROM emeroteca_fascicoli WHERE id = ?", [id])?; return Ok(()); }
        if bare(t)? { c.execute("DELETE FROM emeroteca_fascicoli WHERE id = ?", [t])?; }
        else { let mut k = 2; while { n = format!("{number} ({k})"); taken(&n)?.is_some() } { k += 1; } }
    }
    c.execute("UPDATE emeroteca_fascicoli SET annata_id = ?, numero = ? WHERE id = ?", params![to, n, id])?;
    Ok(())
}

// ---- years and issues --------------------------------------------------------

/// 2 before 10, the ones without a number at the end.
const ORDER: &str = "f.numero = '', CAST(f.numero AS INTEGER), f.numero, f.data_pubblicazione, f.id";

pub(crate) fn year(c: &Connection, masthead: i64, anno: &Value, volume: &str) -> Res<i64> {
    let b = json!({ "anno": anno, "volume": volume });
    let n: i64 = said(anno).parse().map_err(|_| bad(if said(anno).is_empty() { "L’anno è obbligatorio." } else { "Valore non valido." }, "anno"))?;
    match one(c, "SELECT id FROM emeroteca_annate WHERE testata_id = ? AND anno = ? AND volume = ?", &[int(masthead), int(n), txt(text::trim(volume))])? { Some(i) => Ok(i), None => put(c, &YEAR, None, &b, &[("testata_id", masthead)]) }
}

pub(crate) fn save_issue(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let mut b = b.clone();
    let old = id.map(|i| row(c, &ISSUE, i)).transpose()?;
    if b["annata_id"].is_null() {
        b.as_object_mut().ok_or_else(gone)?.remove("annata_id");
        // the year may be told by its number, and is made when it is new
        if b.get("anno").is_some() || id.is_none() {
            let t = match &old { Some(o) => one(c, "SELECT testata_id FROM emeroteca_annate WHERE id = ?", &[int(o["annata_id"].as_i64().unwrap_or(0))])?, None => b["testata_id"].as_i64() }.ok_or_else(|| bad("Scegli una testata.", "testata_id"))?;
            row(c, &MASTHEAD, t)?;
            b["annata_id"] = json!(year(c, t, &b["anno"], b["volume"].as_str().unwrap_or(""))?);
        }
    }
    let id = put(c, &ISSUE, id, &b, &[])?;
    let v = row(c, &ISSUE, id)?;
    let t = one(c, "SELECT testata_id FROM emeroteca_annate WHERE id = ?", &[int(v["annata_id"].as_i64().unwrap_or(0))])?.ok_or_else(gone)?;
    if v["numero"] == "" && ["titolo", "data_copertina", "data_pubblicazione"].iter().all(|k| v[*k].is_null()) { return Err(bad("Scrivi almeno il numero, il titolo o la data.", "numero")); }
    if let Some(code) = v["codice"].as_str().filter(|x| old.as_ref().is_none_or(|o| o["codice"] != **x)) {
        let m = row(c, &MASTHEAD, t)?;
        if m["codice_base"] == code || m["issn"].as_str().is_some_and(|i| ean_of(i) == code) { return Err(bad("Questo codice è della testata, uguale su tutti i numeri: aggiungi le 2 o 5 cifre accanto.", "codice")); }
        if let Some(x) = one(c, "SELECT id FROM emeroteca_fascicoli WHERE codice = ? AND id <> ?", &[txt(code), int(id)])? { return Err(Error::new(409, "Esiste già un fascicolo con questo codice.").with(json!({ "field": "codice", "id": x }))); }
    }
    let was = old.as_ref().and_then(|o| o["stato"].as_str()).unwrap_or("");
    follow(c, id, was)?;
    if v["titolo"] != old.map_or(Value::Null, |o| o["titolo"].clone()) { index(c, t)?; }
    Ok(id)
}
/// What goes with a change of state: a claim has its day and is counted, and only what is lent has a borrower.
fn follow(c: &Connection, id: i64, was: &str) -> Res<()> {
    c.execute("UPDATE emeroteca_fascicoli SET reclamato_il = ?, reclami = reclami + 1 WHERE id = ? AND stato = 'reclamato' AND ? <> 'reclamato'", params![catalog::today(), id, was])?;
    c.execute("UPDATE emeroteca_fascicoli SET prestato_a = NULL WHERE id = ? AND stato <> 'prestato'", [id])?;
    Ok(())
}
/// The same state for many, as a click on the grid gives it. A claim made again counts again, one that comes back because a click is undone (`back`) does not.
fn state(c: &Connection, l: &[i64], to: &str, back: bool) -> Res<usize> {
    if !STATES.contains(&to) { return Err(bad("Valore non valido.", "stato")); }
    let mut n = 0;
    for i in l {
        n += c.execute("UPDATE emeroteca_fascicoli SET stato = ? WHERE id = ?", params![to, i])?;
        follow(c, *i, if back { "reclamato" } else { "" })?;
    }
    Ok(n)
}

fn issues(c: &Connection, r: &Req, all: bool) -> Res<Value> {
    let (mut w, mut p): (Vec<String>, Vec<Sql>) = (vec!["1".into()], vec![]);
    for (k, sql) in [("testata", "a.testata_id = ?"), ("annata", "a.id = ?")] { if !r.q(k).is_empty() { w.push(sql.into()); p.push(int(r.q(k).parse().unwrap_or(0))); } }
    match r.q("stato") {
        "" => {}
        "mancano" => w.push(gap()),
        "qui" => w.push(format!("f.stato IN {HOME}")),
        s => { w.push("f.stato = ?".into()); p.push(txt(s)); }
    }
    let w = w.join(" AND ");
    let from = format!("FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id JOIN emeroteca_testate t ON t.id = a.testata_id WHERE {w}");
    let total = one(c, &format!("SELECT count(*) {from}"), &p)?.unwrap_or(0);
    let order = if r.q("sort") == "recenti" { "coalesce(f.data_pubblicazione, a.anno || '-01-01') DESC, f.id DESC".to_string() } else { format!("in_ordine(t.titolo), t.id, a.anno DESC, a.volume DESC, {ORDER}") };
    let (_, page) = paged(r);
    let per: i64 = r.q("per").parse().unwrap_or(500).clamp(1, 2000);
    let limit = if all { String::new() } else { format!("LIMIT {per} OFFSET {}", (page - 1) * per) };
    let v = rows(c, &format!("SELECT f.id, f.annata_id, a.testata_id, t.titolo AS testata, t.periodicita, a.anno, a.volume, f.numero, f.progressivo, f.titolo, f.tipo, f.data_copertina, f.data_pubblicazione, f.pagine, f.copertina, f.pdf IS NOT NULL AS ha_pdf, f.stato, f.condizione, f.reclamato_il, \
        {LATE} AS in_ritardo, (SELECT count(*) FROM emeroteca_articoli x WHERE x.fascicolo_id = f.id) AS articoli {from} ORDER BY {order} {limit}"), &p)?;
    Ok(json!({ "items": v, "total": total, "page": page, "per": per }))
}

fn issue(c: &Connection, id: i64) -> Res<Value> {
    let mut v = rows(c, &format!("SELECT f.*, a.testata_id, a.anno, a.volume, a.rilegata, t.titolo AS testata, t.periodicita, t.logo, coalesce(p.percorso, q.percorso, s.percorso) AS posizione, {LATE} AS in_ritardo FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id JOIN emeroteca_testate t ON t.id = a.testata_id \
        LEFT JOIN posizioni p ON p.id = f.posizione_id LEFT JOIN posizioni q ON q.id = a.posizione_id LEFT JOIN posizioni s ON s.id = t.posizione_id WHERE f.id = ?"), &[int(id)])?.pop().ok_or_else(gone)?;
    v["articoli"] = json!(authored(c, rows(c, &format!("{ARTICLES} WHERE x.fascicolo_id = ? ORDER BY {PAGE}"), &[int(id)])?)?);
    let l = ids(c, &format!("SELECT f.id FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = ? ORDER BY a.anno, a.volume, {ORDER}"), v["testata_id"].as_i64().unwrap_or(0))?;
    let at = l.iter().position(|x| *x == id).unwrap_or(0);
    v["prima"] = json!(at.checked_sub(1).map(|i| l[i]));
    v["dopo"] = json!(l.get(at + 1));
    Ok(v)
}

/// The days a periodical comes out in a year. Without a first day the usual ones: the first of the month, the Mondays of the weeks.
pub fn calendar(every: &str, y: i32, first: Option<NaiveDate>) -> Vec<NaiveDate> {
    let jan = NaiveDate::from_ymd_opt(y, 1, 1).unwrap_or_default();
    let by_days = |from: NaiveDate, n: u64| from.iter_days().step_by(n as usize).take_while(|d| d.year() == y).collect();
    let by_months = |n: u32| { let from = first.unwrap_or(jan); (0..).map_while(|i| from.checked_add_months(Months::new(i * n))).take_while(|d| d.year() == y).collect() };
    match every {
        "quotidiano" => by_days(first.unwrap_or(jan), 1),
        "settimanale" => match first {
            Some(d) => by_days(d, 7),
            None => (1..=53).map_while(|w| NaiveDate::from_isoywd_opt(y, w, chrono::Weekday::Mon)).map(|d| d.max(jan)).collect(),
        },
        "quindicinale" => match first { Some(d) => by_days(d, 14), None => (1..=12).flat_map(|m| [1, 16].map(|d| NaiveDate::from_ymd_opt(y, m, d).unwrap_or(jan))).collect() },
        "mensile" => by_months(1), "bimestrale" => by_months(2), "trimestrale" => by_months(3), "semestrale" => by_months(6), "annuale" => by_months(12),
        _ => vec![],
    }
}

/// Makes the issues of a year, those that are not there yet. `prova`: only says what it would do.
fn generate(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let m = row(c, &MASTHEAD, id)?;
    let y = said(&b["anno"]).parse::<i32>().ok().filter(|y| (1400..=2200).contains(y)).ok_or_else(|| bad("Valore non valido.", "anno"))?;
    let first = Some(said(&b["primo"])).filter(|s| !s.is_empty()).map(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok().filter(|d| d.year() == y).ok_or_else(|| bad("Il primo giorno deve essere nell’anno scelto.", "primo"))).transpose()?;
    let of = |k: &str, least: i64| -> Res<Option<i64>> { let s = said(&b[k]); if s.is_empty() { return Ok(None); } s.parse().ok().filter(|n| (least..=9_999_999).contains(n)).map(Some).ok_or_else(|| bad("Valore non valido.", k)) };
    let (from, many) = (of("da", 0)?.unwrap_or(1), of("quanti", 1)?);
    let days = calendar(m["periodicita"].as_str().unwrap_or(""), y, first);
    let many = many.map_or(days.len(), |n| n as usize);
    if many == 0 { return Err(bad("Indica quanti numeri creare: la periodicità della testata non è definita.", "quanti")); }
    if many > MANY { return Err(bad("Si possono creare al massimo 400 numeri alla volta.", "quanti")); }
    let to = if said(&b["stato"]).is_empty() { "atteso".into() } else { said(&b["stato"]) };
    if !["atteso", "posseduto", "mancante"].contains(&to.as_str()) { return Err(bad("Valore non valido.", "stato")); }
    let volume = said(&b["volume"]);
    let dry = b["prova"] == 1;
    let at = if dry { one(c, "SELECT id FROM emeroteca_annate WHERE testata_id = ? AND anno = ? AND volume = ?", &[int(id), int(y.into()), txt(&volume)])?.unwrap_or(0) } else { year(c, id, &json!(y), &volume)? };
    let (mut new, mut there) = (0, 0);
    for i in 0..many {
        let n = (from + i as i64).to_string();
        if one(c, "SELECT 1 FROM emeroteca_fascicoli WHERE annata_id = ? AND numero = ?", &[int(at), txt(&n)])?.is_some() { there += 1; continue; }
        new += 1;
        if !dry { c.execute("INSERT INTO emeroteca_fascicoli (annata_id, numero, data_pubblicazione, stato) VALUES (?,?,?,?)", params![at, n, days.get(i).map(|d| d.to_string()), to])?; }
    }
    let last = many.min(days.len()).checked_sub(1).map(|i| days[i].to_string());
    Ok(json!({ "nuovi": new, "gia": there, "da": from, "a": from + many as i64 - 1, "primo": days.first().map(|d| d.to_string()), "ultimo": last, "annata_id": at }))
}

// ---- subscriptions -----------------------------------------------------------

const ENDS: &str = "(s.attivo = 1 AND s.scadenza IS NOT NULL AND s.scadenza <= date('now', 'localtime', '+30 days'))";
fn ending(c: &Connection) -> Res<i64> { debug_assert!(ENDS.contains(&SOON.to_string())); Ok(one(c, &format!("SELECT count(*) FROM emeroteca_abbonamenti s WHERE {ENDS}"), &[])?.unwrap_or(0)) }
fn subscriptions(c: &Connection, of: Option<i64>) -> Res<Value> {
    Ok(json!({ "items": rows(c, &format!("SELECT s.*, t.titolo AS testata, {ENDS} AS in_scadenza, CAST(julianday(s.scadenza) - julianday(date('now', 'localtime')) AS INTEGER) AS giorni FROM emeroteca_abbonamenti s JOIN emeroteca_testate t ON t.id = s.testata_id \
        WHERE ?1 IS NULL OR s.testata_id = ?1 ORDER BY s.attivo DESC, s.scadenza IS NULL, CASE WHEN s.attivo = 1 THEN s.scadenza END, s.scadenza DESC, s.id"), &[of.map_or(Sql::Null, int)])? }))
}
fn save_subscription(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    if id.is_none() && b["testata_id"].is_null() { return Err(bad("Scegli una testata.", "testata_id")); }
    if let Some(i) = id { row(c, &SUBSCRIPTION, i)?; }
    let id = put(c, &SUBSCRIPTION, id, b, &[])?;
    let v = row(c, &SUBSCRIPTION, id)?;
    if let (Some(a), Some(z)) = (v["inizio"].as_str(), v["scadenza"].as_str()) { if z < a { return Err(bad("La data di scadenza non può precedere quella di inizio.", "scadenza")); } }
    Ok(id)
}
/// The next period, as long as the one that ends; that one stays in the list, closed.
fn renew(c: &Connection, id: i64) -> Res<i64> {
    let v = row(c, &SUBSCRIPTION, id)?;
    let day = |k: &str| v[k].as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let end = day("scadenza").ok_or_else(|| bad("Scrivi prima quando scade.", "scadenza"))?;
    let from = end.succ_opt().ok_or_else(gone)?;
    let begun = day("inizio").or_else(|| from.checked_sub_months(Months::new(12))).ok_or_else(gone)?;
    // whole months stay whole months, whatever their days
    let whole = (1..=120).find(|m| begun.checked_add_months(Months::new(*m)) == Some(from));
    let to = match whole { Some(m) => from.checked_add_months(Months::new(m)).and_then(|d| d.pred_opt()), None => from.checked_add_signed(end - begun) }.ok_or_else(gone)?;
    c.execute("INSERT INTO emeroteca_abbonamenti (testata_id, fornitore, costo, inizio, scadenza, automatico, note_private) SELECT testata_id, fornitore, costo, ?, ?, automatico, note_private FROM emeroteca_abbonamenti WHERE id = ?", params![from.to_string(), to.to_string(), id])?;
    let new = c.last_insert_rowid();
    c.execute("UPDATE emeroteca_abbonamenti SET attivo = 0 WHERE id = ?", [id])?;
    Ok(new)
}

// ---- articles ----------------------------------------------------------------

/// Where an article came out, whether the issue is here or only its name is known.
const ARTICLES: &str = "SELECT x.*, coalesce(t.titolo, x.contenitore) AS testata, coalesce(t.issn, t.e_issn, x.issn) AS di_issn, coalesce(a.anno, x.anno) AS di_anno, coalesce(nullif(a.volume, ''), x.volume) AS di_volume, coalesce(nullif(f.numero, ''), x.numero) AS di_numero, coalesce(x.data, f.data_copertina, f.data_pubblicazione) AS di_data, \
    f.data_pubblicazione AS uscito, t.tipo AS di_tipo, t.luogo AS di_luogo, coalesce(f.copertina, t.logo) AS immagine, f.titolo AS di_titolo FROM emeroteca_articoli x LEFT JOIN emeroteca_testate t ON t.id = x.testata_id LEFT JOIN emeroteca_fascicoli f ON f.id = x.fascicolo_id LEFT JOIN emeroteca_annate a ON a.id = f.annata_id";
/// In the order of the pages.
const PAGE: &str = "x.pagine IS NULL, CAST(x.pagine AS INTEGER), x.pagine, x.id";

pub(crate) fn authored(c: &Connection, mut v: Vec<Value>) -> Res<Vec<Value>> {
    for x in &mut v {
        x["autori"] = json!(rows(c, "SELECT a.id, a.nome, a.pseudonimo, j.ruolo FROM emeroteca_articoli_autori j JOIN autori a ON a.id = j.autore_id WHERE j.articolo_id = ? ORDER BY j.ordine, a.id", &[int(x["id"].as_i64().unwrap_or(0))])?);
        let o = x.as_object_mut().unwrap();
        o.insert("ha_pdf".into(), json!(o["pdf"].is_string()));
        for k in ["cerca", "cerca_fold", "pdf"] { o.remove(k); }
    }
    Ok(v)
}
pub(crate) fn articles(c: &Connection, r: &Req, all: bool) -> Res<Value> {
    let (mut w, mut p): (Vec<String>, Vec<Sql>) = (vec!["1".into()], vec![]);
    seek(r.q("q"), "x", &mut w, &mut p);
    for (k, sql) in [("testata", "x.testata_id = ?"), ("fascicolo", "x.fascicolo_id = ?"), ("autore", "x.id IN (SELECT articolo_id FROM emeroteca_articoli_autori WHERE autore_id = ?)")] { if !r.q(k).is_empty() { w.push(sql.into()); p.push(int(r.q(k).parse().unwrap_or(0))); } }
    for (k, sql) in [("tipo", "x.tipo = ?"), ("lingua", "instr(', ' || x.lingua || ',', ', ' || ? || ',') > 0")] { if !r.q(k).is_empty() { w.push(sql.into()); p.push(txt(r.q(k))); } }
    let w = w.join(" AND ");
    let total = one(c, &format!("SELECT count(*) FROM emeroteca_articoli x WHERE {w}"), &p)?.unwrap_or(0);
    let order = match r.q("sort") { "titolo" => "in_ordine(x.titolo), x.id".to_string(), "recenti" => "x.id DESC".into(), _ => format!("di_anno IS NULL, di_anno DESC, uscito DESC, CAST(di_numero AS INTEGER) DESC, {PAGE}") };
    let (per, page) = paged(r);
    let limit = if all { String::new() } else { format!("LIMIT {per} OFFSET {}", (page - 1) * per) };
    Ok(json!({ "items": authored(c, rows(c, &format!("{ARTICLES} WHERE {w} ORDER BY {order} {limit}"), &p)?)?, "total": total, "page": page, "per": per }))
}
pub(crate) fn article(c: &Connection, id: i64) -> Res<Value> {
    let mut v = authored(c, rows(c, &format!("{ARTICLES} WHERE x.id = ?"), &[int(id)])?)?.pop().ok_or_else(gone)?;
    v["citazioni"] = io::citations(&v);
    // the others of the same issue, or else of the same people
    let near = if v["fascicolo_id"].is_i64() { ("x.fascicolo_id = ?1", v["fascicolo_id"].as_i64()) } else { ("x.id IN (SELECT o.articolo_id FROM emeroteca_articoli_autori o JOIN emeroteca_articoli_autori m ON m.autore_id = o.autore_id WHERE m.articolo_id = ?1)", Some(id)) };
    v["vicini"] = json!(authored(c, rows(c, &format!("{ARTICLES} WHERE {} AND x.id <> ?2 ORDER BY {PAGE} LIMIT 8", near.0), &[near.1.map_or(Sql::Null, int), int(id)])?)?);
    Ok(v)
}
pub(crate) fn save_article(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    if let Some(i) = id { row(c, &ARTICLE, i)?; }
    let id = put(c, &ARTICLE, id, b, &[])?;
    // what the issue and the masthead say is not written twice: it would stay behind when they change
    c.execute("UPDATE emeroteca_articoli SET testata_id = (SELECT a.testata_id FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE f.id = fascicolo_id), anno = NULL, volume = NULL, numero = NULL WHERE id = ? AND fascicolo_id IS NOT NULL", [id])?;
    c.execute("UPDATE emeroteca_articoli SET contenitore = NULL, issn = NULL WHERE id = ? AND testata_id IS NOT NULL", [id])?;
    if let Some(l) = b["autori"].as_array() {
        c.execute("DELETE FROM emeroteca_articoli_autori WHERE articolo_id = ?", [id])?;
        for (n, x) in l.iter().take(50).enumerate() {
            let role = x["ruolo"].as_str().unwrap_or(if n == 0 { "principale" } else { "co-autore" });
            if !ROLES.contains(&role) { return Err(bad("Valore non valido.", "autori")); }
            if let Some(a) = catalog::id_or_name(c, if x["id"].is_i64() { &x["id"] } else { x }, "autori")? { c.execute("INSERT OR IGNORE INTO emeroteca_articoli_autori (articolo_id, autore_id, ruolo, ordine) VALUES (?,?,?,?)", params![id, a, role, n as i64])?; }
        }
    }
    index_article(c, id)?;
    Ok(id)
}

// ---- files -------------------------------------------------------------------

/// Whether a file of this name is the PDF of an issue or of an article.
pub fn is_file(name: &str) -> bool { re!(r"\Ae[pa]\d{1,19}-\d{1,20}\.pdf\z").is_match(name) }

/// Puts a picture or a PDF in place of the one there, or takes it away.
fn attach(app: &App, k: &Kind, id: i64, col: &str, whose: &str, bytes: Option<&[u8]>) -> Res<Value> {
    let old = row(&app.db(), k, id)?[col].take();
    let name = match bytes {
        None => None,
        Some(b) if col == "pdf" => {
            if b.len() > archives::LARGEST { return Err(Error::new(413, "Il file supera i 100 MB.")); }
            if !b.starts_with(b"%PDF-") { return Err(Error::new(422, "Il file non è un PDF.")); }
            Some(archives::keep(app, &format!("{whose}{id}"), "pdf", b)?)
        }
        Some(b) => {
            if b.len() > 10 * 1024 * 1024 { return Err(Error::new(413, "L'immagine supera i 10 MB.")); }
            let img = pictures::photo(b).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
            Some(archives::keep(app, &format!("{whose}{id}"), "jpg", &img)?)
        }
    };
    let n = tx(app, |c| Ok(c.execute(&format!("UPDATE {} SET {col} = ? WHERE id = ?", k.table), params![name, id])?));
    if !matches!(n, Ok(1)) { if let Some(n) = &name { let _ = std::fs::remove_file(app.dir.join("copertine").join(n)); } n?; return Err(gone()); }
    drop_covers(app, &[&old]);
    Ok(json!({ "file": name }))
}
/// The PDF of an issue (`p`) or of an article (`a`), with the name it is saved under.
pub fn read(app: &App, what: &str, id: i64) -> Res<(String, Vec<u8>)> {
    let c = app.db();
    let v = if what == "a" { article(&c, id)? } else { issue(&c, id)? };
    let s = |k: &str| v[k].as_str().unwrap_or("");
    let title = if what == "a" { s("titolo").to_string() } else { format!("{} {} {}", s("testata"), v["anno"], s("numero")) };
    let file = c.query_row(&format!("SELECT pdf FROM {} WHERE id = ?", if what == "a" { ARTICLE.table } else { ISSUE.table }), [id], |r| r.get::<_, Option<String>>(0))?.filter(|n| is_file(n)).ok_or_else(gone)?;
    drop(c);
    let bytes = std::fs::read(app.dir.join("copertine").join(file)).map_err(|_| gone())?;
    let title: String = text::collapse(&title).chars().take(120).collect();
    Ok((format!("{}.pdf", archives::safe_title(&title, "documento")), bytes))
}

/// What a barcode says: the masthead it is of, the issue if it is already here, and the number beside the bars.
fn code(c: &Connection, s: &str) -> Res<Value> {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    if d.len() < 8 { return Err(bad("Codice a barre non valido.", "codice")); }
    let i = issn_in(&d);
    let base = d.get(..13).unwrap_or(&d);
    let m = rows(c, "SELECT id, titolo FROM emeroteca_testate WHERE codice_base = ?1 OR issn = ?2 ORDER BY codice_base = ?1 DESC LIMIT 1", &[txt(base), i.clone().map_or(Sql::Null, Sql::Text)])?.pop();
    let f = rows(c, "SELECT id, stato FROM emeroteca_fascicoli WHERE codice = ?", &[txt(&d)])?.pop();
    let extra = d.get(13..).unwrap_or("").trim_start_matches('0');
    // the issue that was awaited with this number, in the last year there is
    let awaited = match (&m, &f) { (Some(m), None) if !extra.is_empty() => rows(c, "SELECT f.id, f.numero, a.anno FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = ? AND f.numero = ? AND f.stato IN ('atteso', 'reclamato') ORDER BY a.anno DESC LIMIT 1", &[int(m["id"].as_i64().unwrap_or(0)), txt(extra)])?.pop(), _ => None };
    Ok(json!({ "codice": d, "issn": i, "testata": m, "fascicolo": f, "atteso": awaited, "numero": extra }))
}

/// Makes a restored library sound: no masthead that comes from itself.
pub(crate) fn mend(c: &Connection) -> Res<()> {
    for col in ["precedente_id", "supplemento_di"] {
        c.execute(&format!("UPDATE emeroteca_testate SET {col} = NULL WHERE id NOT IN (WITH RECURSIVE t(id) AS (SELECT id FROM emeroteca_testate WHERE {col} IS NULL UNION SELECT g.id FROM emeroteca_testate g JOIN t ON g.{col} = t.id) SELECT id FROM t)"), [])?;
    }
    Ok(())
}

// ---- the addresses -----------------------------------------------------------

fn made(id: i64) -> Reply { Reply::Json(201, json!({ "id": id })) }
fn ok(v: Value) -> Res<Reply> { Ok(Reply::Json(200, v)) }

/// Everything under `/api/periodicals`.
pub(crate) fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    let list = |b: &Value| -> Vec<i64> { b["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() };
    let copy = |why: &str| copies::make(app, &app.db(), why).map(drop);
    let file = |name: String, mime: &str, bytes: Vec<u8>| Ok(Reply::File { name, mime: mime.into(), bytes });
    match (m, p) {
        ("GET", []) => ok(mastheads(&app.db(), r, false)?),
        ("POST", []) => { let b = r.json()?; Ok(made(tx(app, |c| save_masthead(c, None, &b))?)) }
        ("GET", ["summary"]) => ok(summary(&app.db())?),
        ("GET", ["code"]) => ok(code(&app.db(), r.q("v"))?),
        ("GET", ["export"]) => { let (name, mime, bytes) = io::export(&app.db(), r.q("cosa"))?; file(name.into(), mime, bytes) }
        ("POST", ["import"]) => {
            let run = r.q("esegui") == "1";
            if run { copy("importazione")?; }
            ok(io::import(&app.db(), r.q("cosa"), &r.body, run)?)
        }
        ("DELETE", ["years", id]) => {
            let id = num(id)?;
            copy("eliminazione")?;
            let files = tx(app, |c| {
                let t = row(c, &YEAR, id)?["testata_id"].as_i64().unwrap_or(0);
                let f = files_of(c, "annata_id = ?", id)?;
                settle(c, "annata_id = ?", id)?;
                c.execute("DELETE FROM emeroteca_annate WHERE id = ?", [id])?;
                index(c, t)?;
                Ok(f)
            })?;
            drop_covers(app, &files.iter().collect::<Vec<_>>());
            ok(json!({}))
        }
        ("PUT", ["years", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| { row(c, &YEAR, id)?; put(c, &YEAR, Some(id), &b, &[]) })?; ok(json!({ "id": id })) }
        ("GET", ["issues"]) => ok(issues(&app.db(), r, false)?),
        ("PUT", ["issues", "state"]) => { let b = r.json()?; ok(json!({ "cambiati": tx(app, |c| state(c, &list(&b), b["stato"].as_str().unwrap_or(""), b["annulla"] == 1))? })) }
        ("POST", ["issues"]) => { let b = r.json()?; Ok(made(tx(app, |c| save_issue(c, None, &b))?)) }
        ("GET", ["issues", id]) => ok(issue(&app.db(), num(id)?)?),
        ("PUT", ["issues", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| save_issue(c, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", ["issues", id]) => {
            let id = num(id)?;
            copy("eliminazione")?;
            let files = tx(app, |c| {
                let t = issue(c, id)?["testata_id"].as_i64().unwrap_or(0);
                let f = files_of(c, "id = ?", id)?;
                settle(c, "id = ?", id)?;
                c.execute("DELETE FROM emeroteca_fascicoli WHERE id = ?", [id])?;
                index(c, t)?;
                Ok(f)
            })?;
            drop_covers(app, &files.iter().collect::<Vec<_>>());
            ok(json!({}))
        }
        ("POST" | "DELETE", ["issues", id, "cover"]) => ok(attach(app, &ISSUE, num(id)?, "copertina", "ef", (m == "POST").then_some(&r.body))?),
        ("POST" | "DELETE", ["issues", id, "pdf"]) => ok(attach(app, &ISSUE, num(id)?, "pdf", "ep", (m == "POST").then_some(&r.body))?),
        ("POST" | "DELETE", ["articles", id, "pdf"]) => ok(attach(app, &ARTICLE, num(id)?, "pdf", "ea", (m == "POST").then_some(&r.body))?),
        ("GET", [w @ ("issues" | "articles"), id, "pdf"]) => { let (name, bytes) = read(app, if *w == "articles" { "a" } else { "p" }, num(id)?)?; file(name, "application/pdf", bytes) }
        ("GET", ["subscriptions"]) => ok(subscriptions(&app.db(), None)?),
        ("POST", ["subscriptions"]) => { let b = r.json()?; Ok(made(tx(app, |c| save_subscription(c, None, &b))?)) }
        ("PUT", ["subscriptions", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| save_subscription(c, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", ["subscriptions", id]) => { let id = num(id)?; if tx(app, |c| Ok(c.execute("DELETE FROM emeroteca_abbonamenti WHERE id = ?", [id])?))? == 0 { return Err(gone()); } ok(json!({})) }
        ("POST", ["subscriptions", id, "renew"]) => { let id = num(id)?; Ok(made(tx(app, |c| renew(c, id))?)) }
        ("GET", ["articles"]) => ok(articles(&app.db(), r, false)?),
        ("POST", ["articles"]) => { let b = r.json()?; Ok(made(tx(app, |c| save_article(c, None, &b))?)) }
        ("GET", ["articles", "ris"]) => { let v = articles(&app.db(), r, true)?; file("articoli.ris".into(), "application/x-research-info-systems", io::ris(v["items"].as_array().map_or(&[][..], |l| l))) }
        ("GET", ["articles", id, "ris"]) => { let v = article(&app.db(), num(id)?)?; file(format!("articolo-{id}.ris"), "application/x-research-info-systems", io::ris(&[v])) }
        ("GET", ["articles", id]) => ok(article(&app.db(), num(id)?)?),
        ("PUT", ["articles", id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| save_article(c, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", ["articles", id]) => {
            let id = num(id)?;
            copy("eliminazione")?;
            let v = tx(app, |c| { let v = row(c, &ARTICLE, id)?; c.execute("DELETE FROM emeroteca_articoli WHERE id = ?", [id])?; Ok(v) })?;
            drop_covers(app, &[&v["pdf"]]);
            ok(json!({}))
        }
        ("GET", [id]) => {
            let c = app.db();
            ok(crate::dewey::with_name(&c, masthead(&c, num(id)?)?)?)
        }
        ("PUT", [id]) => { let (id, b) = (num(id)?, r.json()?); tx(app, |c| save_masthead(c, Some(id), &b))?; ok(json!({ "id": id })) }
        ("DELETE", [id]) => {
            let id = num(id)?;
            copy("eliminazione")?;
            let files = tx(app, |c| delete_masthead(c, id))?;
            drop_covers(app, &files.iter().collect::<Vec<_>>());
            ok(json!({}))
        }
        ("POST", [id, "merge"]) => {
            let (id, b) = (num(id)?, r.json()?);
            copy("unione")?;
            let files = tx(app, |c| { let mut f = vec![]; for o in list(&b) { f.extend(merge(c, id, o)?); } Ok(f) })?;
            drop_covers(app, &files.iter().collect::<Vec<_>>());
            ok(json!({ "id": id }))
        }
        ("POST", [id, "years"]) => { let (id, b) = (num(id)?, r.json()?); Ok(made(tx(app, |c| { row(c, &MASTHEAD, id)?; put(c, &YEAR, None, &b, &[("testata_id", id)]) })?)) }
        ("POST", [id, "generate"]) => { let (id, b) = (num(id)?, r.json()?); ok(tx(app, |c| generate(c, id, &b))?) }
        ("POST" | "DELETE", [id, "logo"]) => ok(attach(app, &MASTHEAD, num(id)?, "logo", "et", (m == "POST").then_some(&r.body))?),
        _ => Err(gone()),
    }
}
