//! The people of the house: the same shelves, and for each one what they read, their votes, notes, goals and wishes.
//! Who keeps the library is not in the table: what was here before anybody else came is theirs, where it always was.
//!
//! Whoever asks is remembered for the length of the request, and the connection shows the library as that person sees
//! it: `libri`, `letture`, `sedute` and `appunti` become views of their own data, without the items kept from them. For
//! who does not see everything the same happens to all that hangs from an item, and to the names known only through it.
//! So everything that reads needs to know nothing of this. What writes in any of them names the real table, `main.libri`:
//! one that forgets fails at once, because a view takes no changes.
use crate::{catalog, db, text, App, Error, Res};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::cell::Cell;

/// What belongs to a person and not to the item, with what it is for somebody who has not touched it yet.
pub const OWN: [(&str, &str); 10] = [("stato_lettura", "'da_leggere'"), ("date_started", ""), ("date_read", ""), ("pagina_corrente", ""), ("avanzamento_in", "CASE WHEN l.tipo_media IN ('audiolibro','dvd') THEN 'minuti' ELSE 'pagine' END"),
    ("rating", ""), ("review", ""), ("private_comment", ""), ("preferito", "0"), ("desidera", "0")];
/// Who only looks; who may also lend and take back; who may change the library.
pub const LEVELS: [&str; 3] = ["guarda", "presta", "gestisce"];
pub const NOW: &str = "lettore_ora";

/// `limited`: the items kept from this person are not there. Not at the computer, where everything can be done.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Who { pub id: i64, pub limited: bool, pub away: bool }
pub const OWNER: Who = Who { id: 0, limited: false, away: false };
/// The same rights through the door of home.rs: what is kept from whom, and whom the computer calls, is not decided there.
pub const FAR: Who = Who { away: true, ..OWNER };
/// The tables as they are, with everybody's data: for copies and whole files.
pub const ALL: Who = Who { id: -1, ..OWNER };

thread_local!(static WHO: Cell<Who> = const { Cell::new(OWNER) });
/// As long as this lives, the library is read and written as somebody.
pub struct As(Who);
impl As { pub fn new(w: Who) -> As { As(WHO.replace(w)) } }
impl Drop for As { fn drop(&mut self) { WHO.set(self.0); } }
pub fn who() -> Who { WHO.get() }
/// The person of now as the tables write them: nothing for who keeps the library.
pub fn id() -> Option<i64> { Some(who().id).filter(|i| *i > 0) }
/// The name of a setting each one has of their own.
/// It goes with their code: the numbers begin again in every library, and would hand it to somebody else.
pub fn mine(c: &Connection, k: &str) -> Res<String> {
    let Some(i) = id() else { return Ok(k.into()) };
    Ok(format!("{k}@{}", c.query_row("SELECT codice FROM lettori WHERE id = ?", [i], |r| r.get::<_, String>(0)).optional()?.ok_or_else(gone)?))
}
const WHOSE: &str = "substr(chiave, instr(chiave, '@') + 1)";
/// The settings that were kept by number take the code of who has that number, in the library they were written in.
pub fn by_code(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(&format!("UPDATE OR REPLACE main.impostazioni SET chiave = substr(chiave, 1, instr(chiave, '@')) || (SELECT r.codice FROM main.lettori r WHERE CAST(r.id AS TEXT) = {WHOSE}) \
        WHERE instr(chiave, '@') > 0 AND {WHOSE} NOT IN (SELECT codice FROM main.lettori) AND {WHOSE} IN (SELECT CAST(id AS TEXT) FROM main.lettori)"))
}
/// What is of nobody in this library goes: it was of a person of the one before it.
pub fn orphans(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(&format!("DELETE FROM main.impostazioni WHERE instr(chiave, '@') > 0 AND {WHOSE} NOT IN (SELECT codice FROM main.lettori)"))
}

/// Whose eyes the connection has to have: with nobody else at home the tables themselves are enough.
pub(crate) fn wanted(c: &Connection) -> rusqlite::Result<Who> {
    let w = who();
    if w.id != 0 { return Ok(w); }
    Ok(if c.prepare_cached("SELECT EXISTS (SELECT 1 FROM main.lettori)")?.query_row([], |r| r.get(0))? { OWNER } else { ALL })
}
type Joined = &'static [(&'static str, &'static str)];
/// What can only be known through an item: (table, where it is joined to an item, whether these stand one under another).
/// For who does not see every item there are only those of an item they see, and what these are in.
const THROUGH: [(&str, Joined, bool); 7] = [
    ("autori", &[("libri_autori", "autore_id")], false), ("editori", &[("libri_editori", "editore_id")], false), ("raccolte", &[("raccolte_libri", "raccolta_id")], false), ("tag", &[("libri_tag", "tag_id")], false),
    ("generi", &[("libri", "genere_id")], true), ("collane", &[("libri", "collana_id"), ("libri_collane", "collana_id")], true), ("posizioni", &[("libri", "posizione_id"), ("copie", "posizione_id")], true),
];

/// Whether the item `l` is kept from the person `r` (a number, or where to find one): by hand, by a tag, by its age. The only
/// place that says it, for the eyes of a person and for what is shown to everybody (site.rs).
pub(crate) fn kept(r: &str) -> String {
    format!("(EXISTS (SELECT 1 FROM main.nascosti n WHERE n.lettore_id = {r} AND n.libro_id = l.id) OR EXISTS (SELECT 1 FROM main.nascosti_tag n JOIN main.libri_tag t ON t.tag_id = n.tag_id WHERE n.lettore_id = {r} AND t.libro_id = l.id) \
        OR coalesce(eta(l.classificazione_eta) > (SELECT eta FROM main.lettori WHERE id = {r}), 0))")
}

/// From whom some items are kept, and whether they are out of the public page.
pub(crate) struct Held { pub from: Vec<i64>, pub out: bool }
pub(crate) fn held(c: &Connection, books: &[i64]) -> Res<Held> {
    let mut h = Held { from: vec![], out: false };
    for b in books {
        h.from.extend(c.prepare_cached(&format!("SELECT r.id FROM main.lettori r JOIN main.libri l WHERE l.id = ? AND {}", kept("r.id")))?.query_map([b], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?);
        h.out |= c.prepare_cached("SELECT non_pubblicare = 1 OR EXISTS (SELECT 1 FROM main.libri_tag j JOIN main.tag t ON t.id = j.tag_id WHERE j.libro_id = l.id AND t.fuori_pagina) FROM main.libri l WHERE id = ?")?.query_row([b], |r| r.get(0)).optional()? == Some(true);
    }
    Ok(h)
}
impl Held {
    /// After a change to an item: from whom it is no longer kept by a tag or its age it is by itself, and so off the page.
    pub(crate) fn stay(&self, c: &Connection, book: i64) -> Res<()> {
        let now = held(c, &[book])?;
        for r in self.from.iter().filter(|r| !now.from.contains(r)) { c.execute("INSERT OR IGNORE INTO main.nascosti (lettore_id, libro_id) VALUES (?, ?)", [*r, book])?; }
        if self.out && !now.out { c.execute("UPDATE main.libri SET non_pubblicare = 1 WHERE id = ?", [book])?; }
        Ok(())
    }
}
/// A change made to an item: at the computer it may open it to somebody, from far it may not.
pub(crate) fn firm<T>(c: &Connection, book: Option<i64>, change: impl FnOnce() -> Res<T>) -> Res<T> {
    let Some(b) = book.filter(|_| who().away) else { return change() };
    let h = held(c, &[b])?;
    let done = change()?;
    h.stay(c, b)?;
    Ok(done)
}

/// Gives the connection the eyes of a person.
pub(crate) fn see(c: &Connection, w: Who) -> rusqlite::Result<()> {
    let had: Vec<String> = c.prepare("SELECT name FROM temp.sqlite_master WHERE type = 'view'")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut sql: String = had.iter().map(|t| format!("DROP VIEW temp.{t};")).collect();
    let limited = w.id > 0 && w.limited;
    if w.id >= 0 {
        let i = if w.id == 0 { "NULL".into() } else { w.id.to_string() };
        for t in ["letture", "sedute", "appunti", "segni"] { let of = if t == "segni" { "digitale_id IN (SELECT id FROM digitali)" } else { "libro_id IN (SELECT id FROM libri)" }; sql += &format!("CREATE TEMP VIEW {t} AS SELECT * FROM main.{t} WHERE lettore_id IS {i}{};", if limited { format!(" AND {of}") } else { String::new() }); }
    }
    if w.id > 0 {
        // a file is of everybody, the place in it is of each one
        let cols: Vec<String> = c.prepare("SELECT name FROM pragma_table_info('digitali', 'main')")?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter()
            .map(|k| match k.as_str() { "punto" | "fatto" | "letto_il" | "seduta_id" => format!("p.{k}"), "secondi" => "coalesce(p.secondi, 0) AS secondi".into(), _ => format!("d.{k}") }).collect();
        sql += &format!("CREATE TEMP VIEW digitali AS SELECT {} FROM main.digitali d LEFT JOIN main.digitali_lettori p ON p.lettore_id = {} AND p.digitale_id = d.id {};", cols.join(", "), w.id, if limited { "WHERE d.libro_id IN (SELECT id FROM libri)" } else { "" });
        let cols: Vec<String> = c.prepare("SELECT name FROM pragma_table_info('libri', 'main')")?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter()
            .map(|k| match OWN.iter().find(|x| x.0 == k) { None => format!("l.{k}"), Some((_, "")) => format!("p.{k}"), Some((_, d)) => format!("coalesce(p.{k}, {d}) AS {k}") }).collect();
        let hidden = if w.limited { format!("WHERE NOT {}", kept(&w.id.to_string())) } else { String::new() };
        sql += &format!("CREATE TEMP VIEW libri AS SELECT {} FROM main.libri l LEFT JOIN main.personali p ON p.lettore_id = {} AND p.libro_id = l.id {hidden};", cols.join(", "), w.id);
    }
    if limited {
        // whatever is of an item goes with it, also in the tables of tomorrow; those of the people of the house are above
        let of: Vec<String> = c.prepare("SELECT m.name FROM main.sqlite_master m JOIN pragma_table_info(m.name, 'main') t ON t.name = 'libro_id' WHERE m.type = 'table'")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for t in of.iter().filter(|t| !["letture", "sedute", "appunti", "digitali", "personali", "nascosti"].contains(&t.as_str())) { sql += &format!("CREATE TEMP VIEW {t} AS SELECT * FROM main.{t} x WHERE x.libro_id IS NULL OR EXISTS (SELECT 1 FROM libri l WHERE l.id = x.libro_id);"); }
        // asked of one row at a time, by its number: a page of items asks for a few names, and does not go through all of them
        for (t, from, tree) in THROUGH {
            let is = if tree { "IN (SELECT id FROM s)" } else { "= x.id" };
            let any: Vec<String> = from.iter().map(|(j, k)| if *j == "libri" { format!("EXISTS (SELECT 1 FROM libri l WHERE l.{k} {is} AND l.deleted_at IS NULL)") } else { format!("EXISTS (SELECT 1 FROM main.{j} j JOIN libri l ON l.id = j.libro_id WHERE j.{k} {is} AND l.deleted_at IS NULL)") }).collect();
            // the periodicals are for all who look: so is who writes them, who prints them and where they stand
            let papers: &[(&str, &str)] = match t { "autori" => &[("emeroteca_articoli_autori", "autore_id")], "editori" => &[("emeroteca_testate_editori", "editore_id")], "generi" => &[("emeroteca_testate", "genere_id")],
                "posizioni" => &[("emeroteca_testate", "posizione_id"), ("emeroteca_annate", "posizione_id"), ("emeroteca_fascicoli", "posizione_id")], _ => &[] };
            let any = any.into_iter().chain(papers.iter().map(|(j, k)| format!("EXISTS (SELECT 1 FROM {j} j WHERE j.{k} {is})"))).collect::<Vec<_>>().join(" OR ");
            sql += &if tree { format!("CREATE TEMP VIEW {t} AS SELECT * FROM main.{t} x WHERE (WITH RECURSIVE s(id) AS (SELECT x.id UNION SELECT g.id FROM main.{t} g JOIN s ON g.parent_id = s.id) SELECT {any});") }
                else if let Some(known) = ["autori", "editori"].contains(&t).then(|| any.replace("l.deleted_at IS NULL", "l.deleted_at IS NULL AND l.is_desiderata = 0")) {
                    // anybody can write a name in a wish: what the library knows of them is told only with an item of the
                    // library, or a wish would open the page of who is on hidden items alone
                    let cols: Vec<String> = c.prepare("SELECT name FROM pragma_table_info(?, 'main')")?.query_map([t], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter()
                        .map(|k| if ["id", "nome", "chiave"].contains(&k.as_str()) { format!("x.{k}") } else { format!("d.{k}") }).collect();
                    format!("CREATE TEMP VIEW {t} AS SELECT {} FROM main.{t} x LEFT JOIN main.{t} d ON d.id = x.id AND ({known}) WHERE {any};", cols.join(", "))
                } else { format!("CREATE TEMP VIEW {t} AS SELECT * FROM main.{t} x WHERE {any};") };
        }
    }
    c.execute_batch(&sql)
}

/// Whose the views of a connection are, when it has any.
pub(crate) fn views(c: &Connection) -> rusqlite::Result<Option<Who>> {
    if c.query_row("SELECT EXISTS (SELECT 1 FROM temp.sqlite_master WHERE type = 'view')", [], |r| r.get(0))? { wanted(c).map(Some) } else { Ok(None) }
}

/// What a classification that is written and cannot be read asks for: more than any person has.
pub const UNREAD: i64 = 100;
/// The age a classification asks for. A number counts wherever it is written, a label when it is all there is or stands
/// beside a number: a letter inside a sentence says nothing. For everybody (0) is only what is exactly a label that means it, and what is
/// not understood is `UNREAD`: the doubt hides. Nothing when there is no classification.
pub fn age(s: &str) -> Option<i64> {
    let s = text::collapse(&text::fold(s)).to_uppercase().replace("V.M.", "VM");
    if s.is_empty() { return None; }
    let label = re!(r"\A(?:(?:ESRB|PEGI|FSK|USK|MPAA?|BBFC|CNC|RATED|RATING|CLASSIFICAZIONE)\b\s*:?\s*)?(.*)\z").captures(&s).map_or(s.as_str(), |m| m.get(1).map_or("", |m| m.as_str()));
    match label {
        "G" | "U" | "E" | "EC" | "TP" | "AL" | "TV-G" | "TV-Y" | "PER TUTTI" | "T (PER TUTTI)" | "FILM PER TUTTI" | "TOUS PUBLICS" | "TOUT PUBLIC" | "EVERYONE" | "E (EVERYONE)" | "ALL AGES" | "GENERAL AUDIENCES" | "OHNE ALTERSBESCHRANKUNG" | "TILLADT FOR ALLE" => return Some(0),
        "PG" | "TV-PG" => return Some(8),
        // for a game it is thirteen, for an Italian film it is everybody: the one that shows less
        "T" | "TEEN" => return Some(13),
        "R" | "M" | "MA" | "TV-MA" => return Some(17),
        "AO" | "X" => return Some(18),
        l if re!(r"\A(?:(?:DA|FROM|AB|DE|FRA) )?0 ?(?:\+|(?:-|–|A|TO|BIS|TIL) ?[0-9]{1,2})?(?: ?(?:ANNI|YEARS|ANS|JAHRE|JAHREN|AR))?\z").is_match(l) => return Some(0),
        _ => {}
    }
    // from 8 to 99: the first is the one that counts. A year or a number of minutes is not an age
    let mut end = 0;
    let numbers: Vec<i64> = re!(r"[0-9]+").find_iter(&s).filter_map(|m| {
        let range = end > 0 && re!(r"\A[+]?\s*(?:-|–|A|TO|BIS|TIL|AL|ANS A)\s*\z").is_match(&s[end..m.start()]);
        end = m.end();
        m.as_str().parse().ok().filter(|n| (1..=21).contains(n) && !range)
    }).collect();
    // a word that can only make it stricter counts also among others; a letter only beside a number, which says that this
    // is a classification and not a sentence
    let words = s.split(|c: char| !c.is_alphanumeric()).filter_map(|w| match w {
        "MATURE" => Some(17), "XXX" | "ADULTS" | "ADULTI" => Some(18),
        _ if numbers.is_empty() => None,
        "T" | "TEEN" => Some(13), "R" | "M" | "MA" => Some(17), "AO" | "X" => Some(18), _ => None,
    }).max();
    Some(numbers.iter().copied().chain(words).max().unwrap_or(UNREAD))
}

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }

/// Writes in an item what is the person's own.
pub fn write(c: &Connection, book: i64, cols: &[&str], mut vals: Vec<Sql>) -> Res<()> {
    if cols.is_empty() { return Ok(()); }
    let set = |of: &str| cols.iter().map(|k| format!("{k} = {of}{}", if of.is_empty() { "?" } else { k })).collect::<Vec<_>>().join(", ");
    match id() {
        None => { vals.push(Sql::Integer(book)); c.execute(&format!("UPDATE main.libri SET {}, updated_at = datetime('now') WHERE id = ?", set("")), params_from_iter(vals))?; }
        Some(i) => {
            vals.extend([Sql::Integer(i), Sql::Integer(book)]);
            c.execute(&format!("INSERT INTO personali ({}, lettore_id, libro_id) VALUES ({}) ON CONFLICT (lettore_id, libro_id) DO UPDATE SET {}", cols.join(", "), vec!["?"; vals.len()].join(", "), set("excluded.")), params_from_iter(vals))?;
        }
    }
    Ok(())
}

/// The data of the others follow an item that becomes one with another; what they had written of `keep` stays.
pub fn moved(c: &Connection, from: i64, keep: i64) -> Res<()> {
    let own: Vec<&str> = OWN.iter().map(|x| x.0).collect();
    let set: Vec<String> = own.iter().map(|k| match *k {
        "stato_lettura" => "stato_lettura = CASE personali.stato_lettura WHEN 'da_leggere' THEN excluded.stato_lettura ELSE personali.stato_lettura END".into(),
        "preferito" | "desidera" => format!("{k} = max(personali.{k}, excluded.{k})"),
        k => format!("{k} = coalesce(personali.{k}, excluded.{k})"),
    }).collect();
    c.execute(&format!("INSERT INTO personali (lettore_id, libro_id, {0}) SELECT lettore_id, ?1, {0} FROM personali WHERE libro_id = ?2 ON CONFLICT (lettore_id, libro_id) DO UPDATE SET {1}", own.join(", "), set.join(", ")), params![keep, from])?;
    c.execute("INSERT OR IGNORE INTO nascosti (lettore_id, libro_id) SELECT lettore_id, ?1 FROM nascosti WHERE libro_id = ?2", params![keep, from])?;
    Ok(())
}

const LIST: &str = "SELECT r.*, (SELECT count(*) FROM main.nascosti n JOIN main.libri l ON l.id = n.libro_id WHERE n.lettore_id = r.id AND l.deleted_at IS NULL) AS nascosti FROM lettori r";
fn whole(c: &Connection, mut r: Value) -> Res<Value> {
    r["tag"] = json!(catalog::rows(c, "SELECT t.id, t.nome, t.colore FROM nascosti_tag n JOIN tag t ON t.id = n.tag_id WHERE n.lettore_id = ? ORDER BY in_ordine(t.nome)", &[Sql::Integer(r["id"].as_i64().unwrap_or(0))])?);
    Ok(r)
}
pub fn list(c: &Connection) -> Res<Vec<Value>> { catalog::rows(c, &format!("{LIST} ORDER BY r.id"), &[])?.into_iter().map(|r| whole(c, r)).collect() }
pub fn get(c: &Connection, i: i64) -> Res<Value> { whole(c, catalog::rows(c, &format!("{LIST} WHERE r.id = ?"), &[Sql::Integer(i)])?.pop().ok_or_else(gone)?) }
/// Found by the code their devices keep: the number may be of somebody else in a library put back from a copy.
pub fn coded(c: &Connection, code: &str) -> Res<Option<Value>> { Ok(catalog::rows(c, "SELECT * FROM lettori WHERE codice = ?", &[Sql::Text(code.into())])?.pop()) }

/// Who sits at the computer now.
pub fn here(app: &App) -> Who {
    let c = app.db();
    db::setting(&c, NOW).ok().flatten().filter(|s| !s.is_empty()).and_then(|k| coded(&c, &k).ok().flatten()).and_then(|r| r["id"].as_i64()).map_or(OWNER, |id| Who { id, ..OWNER })
}

pub fn save(c: &Connection, i: Option<i64>, b: &Value) -> Res<i64> {
    let old = i.map(|i| get(c, i)).transpose()?;
    let name = b["nome"].as_str().map(|s| text::collapse(s).chars().filter(|x| !x.is_control()).take(60).collect::<String>());
    if name.as_ref().is_some_and(|n| n.is_empty()) || old.is_none() && name.is_none() { return Err(bad("Scrivi il nome.", "nome")); }
    if let Some(n) = &name {
        if c.query_row("SELECT 1 FROM lettori WHERE piega(nome) = piega(?) AND id IS NOT ?", params![n, i], |_| Ok(())).optional()?.is_some() { return Err(bad("C’è già qualcuno con questo nome.", "nome")); }
    }
    let level = b["livello"].as_str().or(old.as_ref().and_then(|o| o["livello"].as_str())).unwrap_or(LEVELS[0]).to_string();
    if !LEVELS.contains(&level.as_str()) { return Err(bad("Valore non valido.", "livello")); }
    let age = match b.get("eta") {
        None => old.as_ref().and_then(|o| o["eta"].as_i64()),
        Some(v) if v.is_null() || *v == "" => None,
        Some(v) => Some(v.as_i64().or(v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n| (0..=99).contains(n)).ok_or_else(|| bad("Scrivi un’età in anni.", "eta"))?),
    };
    let i = match i {
        Some(i) => { c.execute("UPDATE lettori SET nome = coalesce(?, nome), livello = ?, eta = ? WHERE id = ?", params![name, level, age, i])?; i }
        None => { c.execute("INSERT INTO lettori (codice, nome, livello, eta) VALUES (lower(hex(randomblob(8))), ?, ?, ?)", params![name, level, age])?; c.last_insert_rowid() }
    };
    if let Some(t) = b["tag"].as_array() {
        c.execute("DELETE FROM nascosti_tag WHERE lettore_id = ?", [i])?;
        for t in t.iter().filter_map(Value::as_i64) { c.execute("INSERT OR IGNORE INTO nascosti_tag (lettore_id, tag_id) SELECT ?, id FROM tag WHERE id = ?", params![i, t])?; }
    }
    Ok(i)
}

/// Takes a person away with all that was theirs; gives the code their devices had.
pub fn delete(c: &Connection, i: i64) -> Res<String> {
    let r = get(c, i)?;
    c.execute("DELETE FROM lettori WHERE id = ?", [i])?;
    c.execute("DELETE FROM impostazioni WHERE chiave = 'lettore_ora' AND valore = ?", [r["codice"].as_str()])?;
    orphans(c)?;
    Ok(r["codice"].as_str().unwrap_or("").into())
}

/// For whom an item is not there: everybody with whether it is hidden, and why when it is not by hand.
pub fn hidden(c: &Connection, book: i64) -> Res<Vec<Value>> {
    catalog::get(c, book)?;
    catalog::rows(c, &format!("SELECT r.id, r.nome, r.livello, EXISTS (SELECT 1 FROM nascosti n WHERE n.lettore_id = r.id AND n.libro_id = l.id) AS nascosto, \
        (SELECT t.nome FROM nascosti_tag n JOIN libri_tag j ON j.tag_id = n.tag_id JOIN tag t ON t.id = j.tag_id WHERE n.lettore_id = r.id AND j.libro_id = l.id LIMIT 1) AS per_tag, \
        coalesce(eta(l.classificazione_eta) > r.eta, 0) AS per_eta, coalesce(eta(l.classificazione_eta) = {UNREAD} AND r.eta IS NOT NULL, 0) AS eta_ignota FROM lettori r JOIN main.libri l ON l.id = ? ORDER BY r.id"), &[Sql::Integer(book)])
}
/// The items of `ids` are not there for these people, and are for the others.
pub fn hide(c: &Connection, ids: &[i64], people: &[i64]) -> Res<()> {
    for b in ids {
        catalog::get(c, *b)?;
        c.execute("DELETE FROM nascosti WHERE libro_id = ?", [b])?;
        for p in people { get(c, *p)?; c.execute("INSERT OR IGNORE INTO nascosti (lettore_id, libro_id) VALUES (?, ?)", params![p, b])?; }
    }
    Ok(())
}

/// Items by title and code that each one wants: one more who would like it, or one less.
pub fn wish(c: &Connection, book: i64, yes: bool) -> Res<()> {
    if catalog::get(c, book)?["is_desiderata"] != 1 { return Err(Error::new(409, "Il titolo è già nella collezione.")); }
    write(c, book, &["desidera"], vec![Sql::Integer(yes as i64)])
}
