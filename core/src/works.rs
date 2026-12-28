//! A work and its editions: the records that are the same text, record or film in another dress.
//!
//! `libri.opera` is worked out of each record by itself, like `cerca`: the title as a work has it, who made it, what
//! kind of thing it is. Which records are one work is asked each time: the same key, a number the catalogues give to
//! the work, or what the person said, which is kept in `libri.opera_fissa` and wins.
use crate::{catalog, text, Error, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The numbers the catalogues give to a work whatever its edition. Those of one edition (Goodreads, Google Books,
/// WorldCat, a release of Discogs) are not evidence.
pub const NUMBERS: [&str; 8] = ["ol_opera", "librarything", "discogs_master", "mb_gruppo", "imdb", "tmdb", "wikidata", "bgg"];
/// A book read aloud is that book; a film, a comic, a game made of it are works of their own.
const CLASS: &str = "CASE tipo_media WHEN 'audiolibro' THEN 'libro' ELSE tipo_media END";
fn class(media: &str) -> &str { if media == "audiolibro" { "libro" } else { media } }

/// The title as the work has it: without what one edition says of itself.
pub fn title(t: &str) -> String {
    // " : " is how the cataloguers begin a subtitle; ": " and ". " also part the volumes of a whole, and stay
    let plain = |t: &str| text::collapse(&re!(r"[^\p{L}\p{N}]+").replace_all(t, " "));
    let all = text::fold(t);
    let t = all.split(" : ").next().unwrap_or("");
    let t = re!(r"\([^)]*\)|\[[^\]]*\]").replace_all(t, " ");
    let t = re!(r"\b(?:(?:nuova|prima|seconda|terza|quarta|\d+\s?[aª]?|new|revised|illustrated|unabridged|abridged|annotated|special|deluxe|complete|anniversary|\d+(?:st|nd|rd|th)(?:\s+anniversary)?)\s+)*(?:edizione\b|ediz\b\.?|edition\b|ed\.)(?:\s+(?:e\s+|ed\s+)?(?:integrale|illustrata|speciale|ampliata|aggiornata|riveduta|corretta|accresciuta|tascabile|economica|rilegata|critica|limitata|definitiva|completa|originale|annotata|anastatica|deluxe|a\s+colori)\b)*|\b(?:versione|testo)\s+integrale\b|\b(?:con\s+)?testo\s+(?:\p{L}+\s+)?a\s+fronte\b|\bunabridged\b").replace_all(&t, " ");
    let t = plain(&t);
    let t = re!(r"^(?:il|lo|la|l|i|gli|le|un|uno|una|the|an?|les?|une|el|los|las|der|die|das|ein|eine|den|det|en|et) (.)").replace(&t, "$1").into_owned();
    // a title that is nothing but those words is its own
    if t.is_empty() { plain(&all) } else { t }
}

/// Which work a record is, as far as its own words say: empty without a title or without somebody who made it.
/// `b` is a record as it is read or as a catalogue gives it.
pub fn key(b: &Value) -> String {
    let own = b["extra"]["titolo_originale"].as_str().map(title).filter(|t| !t.is_empty());
    let t = own.unwrap_or_else(|| title(b["titolo"].as_str().unwrap_or("")));
    let names = |roles: &[&str]| b["autori"].as_array().into_iter().flatten()
        .filter(|a| roles.contains(&a["ruolo"].as_str().unwrap_or("principale"))).filter_map(|a| a["nome"].as_str().or(a.as_str())).map(catalog::author_key).filter(|k| !k.is_empty()).min();
    // of two who wrote together either may come first on a cover: the one that comes first in the alphabet stands for both
    let by = [&["principale", "co-autore"][..], &["sceneggiatore"], &["disegnatore"]].iter().find_map(|r| names(r));
    match by { Some(a) if !t.is_empty() => format!("{t}|{a}|{}", class(b["tipo_media"].as_str().unwrap_or("libro"))), _ => String::new() }
}

/// Every record says which work it is: for a library that comes from before the works.
pub(crate) fn fill(c: &Connection) -> Res<()> {
    let ids: Vec<i64> = c.prepare("SELECT id FROM main.libri")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for i in ids { c.execute("UPDATE main.libri SET opera = ? WHERE id = ?", params![key(&catalog::get_any(c, i)?), i])?; }
    Ok(())
}

/// What stays in the library or was in it: not what is in the bin. Something that left is told with the editions
/// when the library keeps what leaves. `l`: the name the table has in the question, with its dot.
fn here(c: &Connection, l: &str) -> Res<String> {
    let left = c.prepare_cached("SELECT 1 FROM pragma_table_info('libri', 'main') WHERE name = 'uscito'")?.exists([])?;
    Ok(if left { format!("({l}deleted_at IS NULL OR {l}uscito = 1)") } else { format!("{l}deleted_at IS NULL") })
}

/// What the person said of a record: `unita` goes with those of its sign besides its own, `sola` only with them.
fn said(f: Option<&str>) -> Option<(&str, &str)> { f.and_then(|f| f.split_once(':')).filter(|(m, t)| ["unita", "sola"].contains(m) && t.len() == 8 && t.bytes().all(|b| b.is_ascii_hexdigit())) }

/// The records of the same work as this one, itself among them.
pub fn of(c: &Connection, id: i64) -> Res<BTreeSet<i64>> {
    let here = here(c, "l.")?;
    let free = "coalesce(l.opera_fissa, '') NOT LIKE 'sola:%'";
    let signed = format!("SELECT l.id FROM libri l WHERE l.opera_fissa IN ('unita:' || ?1, 'sola:' || ?1) AND {here}");
    let titled = format!("SELECT l.id FROM libri l WHERE l.opera = ? AND {free} AND {here}");
    let numbered = format!("SELECT l.id FROM identificatori a JOIN libri me ON me.id = a.libro_id JOIN identificatori b ON b.schema = a.schema AND b.valore = a.valore JOIN libri l ON l.id = b.libro_id
        WHERE a.libro_id = ? AND a.schema IN ('{}') AND {} = {} AND {free} AND {here}", NUMBERS.join("', '"), CLASS.replace("tipo_media", "l.tipo_media"), CLASS.replace("tipo_media", "me.tipo_media"));
    let (mut all, mut todo) = (BTreeSet::from([id]), vec![id]);
    while let Some(i) = todo.pop() {
        let (key, fixed): (String, Option<String>) = c.prepare_cached("SELECT opera, opera_fissa FROM libri WHERE id = ?")?.query_row([i], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut next: Vec<i64> = vec![];
        let mut ask = |sql: &str, p: &dyn rusqlite::ToSql| -> Res<()> { next.extend(c.prepare_cached(sql)?.query_map([p], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?); Ok(()) };
        let said = said(fixed.as_deref());
        if let Some((_, t)) = said { ask(&signed, &t)?; }
        if said.is_none_or(|s| s.0 != "sola") {
            if !key.is_empty() { ask(&titled, &key)?; }
            ask(&numbered, &i)?;
        }
        for n in next { if all.insert(n) { todo.push(n); } }
    }
    Ok(all)
}

/// A record as it is named among the editions of a work.
fn card(c: &Connection, id: i64) -> Res<Value> {
    let b = catalog::get_any(c, id)?;
    let read: Option<String> = c.prepare_cached("SELECT max(fine) FROM letture WHERE libro_id = ? AND abbandonata = 0")?.query_row([id], |r| r.get(0))?;
    Ok(json!({ "id": id, "titolo": b["titolo"], "sottotitolo": b["sottotitolo"], "autori": b["autori"], "editori": b["editori"].as_array().into_iter().flatten().map(|e| e["nome"].clone()).collect::<Vec<_>>(),
        "anno_pubblicazione": b["anno_pubblicazione"], "lingua": b["lingua"], "formato": b["formato"], "tipo_media": b["tipo_media"], "copertina": b["copertina"],
        "stato": if !b["deleted_at"].is_null() { "uscito" } else if b["is_desiderata"] == 1 { "desiderio" } else { "posseduto" },
        "letto": read.is_some() || b["stato_lettura"] == "letto", "letto_il": read }))
}

/// Owned first, then the wishes, then what left; the oldest edition first.
fn cards(c: &Connection, ids: impl IntoIterator<Item = i64>) -> Res<Vec<Value>> {
    let mut v = ids.into_iter().map(|i| card(c, i)).collect::<Res<Vec<_>>>()?;
    v.sort_by_key(|x| (["posseduto", "desiderio", "uscito"].iter().position(|s| x["stato"] == *s), x["anno_pubblicazione"].as_i64().unwrap_or(i64::MAX), x["id"].as_i64()));
    Ok(v)
}

/// The other editions of a record, and whether the work was read in one of them when it was not in this one.
pub fn editions(c: &Connection, id: i64) -> Res<Value> {
    let fixed: Option<String> = c.query_row(&format!("SELECT opera_fissa FROM libri WHERE id = ? AND {}", here(c, "")?), [id], |r| r.get(0)).optional()?.ok_or_else(|| Error::new(404, "Libro non trovato."))?;
    let (me, items) = (card(c, id)?, cards(c, of(c, id)?.into_iter().filter(|i| *i != id))?);
    let read = items.iter().filter(|x| x["letto"] == true && me["letto"] == false).max_by_key(|x| x["letto_il"].as_str().unwrap_or("").to_string()).map(|x| json!({ "id": x["id"], "quando": x["letto_il"] }));
    Ok(json!({ "items": items, "letta": read, "fissa": said(fixed.as_deref()).map(|s| s.0) }))
}

/// The records of the library that are the work of something not yet saved: what a catalogue found, what a form holds.
pub fn known(c: &Connection, b: &Value, skip: Option<i64>) -> Res<Vec<Value>> {
    let (here, k) = (here(c, "l.")?, key(b));
    let mut seeds: Vec<i64> = if k.is_empty() { vec![] } else { c.prepare_cached(&format!("SELECT l.id FROM libri l WHERE l.opera = ? AND {here}"))?.query_map([&k], |r| r.get(0))?.collect::<Result<_, _>>()? };
    for (s, n) in b["identificatori"].as_object().into_iter().flatten().filter(|(s, _)| NUMBERS.contains(&s.as_str())) {
        let Some(n) = n.as_str().map(String::from).or(n.as_i64().map(|n| n.to_string())) else { continue };
        seeds.extend(c.prepare_cached(&format!("SELECT l.id FROM identificatori a JOIN libri l ON l.id = a.libro_id WHERE a.schema = ? AND a.valore = ? AND {} = ? AND {here}", CLASS.replace("tipo_media", "l.tipo_media")))?
            .query_map(params![s, n, class(b["tipo_media"].as_str().unwrap_or("libro"))], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?);
    }
    let mut all = BTreeSet::new();
    for s in seeds { if !all.contains(&s) { all.extend(of(c, s)?); } }
    cards(c, all.into_iter().filter(|i| Some(*i) != skip))
}

/// What the person says of a record: `stessa` joins it to another, `sola` takes it out of its work, `ripristina`
/// puts back what `prima` said. The caller owns the transaction.
pub fn decide(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let me = catalog::get(c, id)?;
    let now = |i: i64| -> Res<Option<String>> { c.query_row("SELECT opera_fissa FROM main.libri WHERE id = ?", [i], |r| r.get(0)).optional()?.ok_or_else(|| Error::new(404, "Libro non trovato.")) };
    let set = |i: i64, f: Option<String>| -> Res<()> { c.execute("UPDATE main.libri SET opera_fissa = ? WHERE id = ?", params![f, i])?; Ok(()) };
    let sign = || -> Res<String> { Ok(crate::home::hex(&crate::home::random::<4>()?)) };
    let mut before: Vec<(i64, Option<String>)> = vec![];
    if let Some(l) = b["ripristina"].as_array() {
        for x in l {
            let (Some(i), f) = (x["id"].as_i64(), x["opera_fissa"].as_str()) else { return Err(Error::new(422, "Dati non validi.")) };
            if f.is_some() != said(f).is_some() || !(f.is_some() || x["opera_fissa"].is_null()) { return Err(Error::new(422, "Dati non validi.")); }
            before.push((i, now(i)?));
            set(i, f.map(String::from))?;
        }
    } else if let Some(x) = b["stessa"].as_i64() {
        if x == id { return Err(Error::new(422, "Scegli un’altra scheda.")); }
        let other = catalog::get(c, x)?;
        if class(me["tipo_media"].as_str().unwrap_or("")) != class(other["tipo_media"].as_str().unwrap_or("")) { return Err(Error::new(409, "Sono di tipo diverso: un film e il romanzo da cui è tratto restano due opere.")); }
        let (mine, theirs) = (now(id)?, now(x)?);
        let (mine, theirs) = (said(mine.as_deref()), said(theirs.as_deref()));
        let t = match (theirs, mine) { (Some(s), _) | (None, Some(s)) => s.1.to_string(), _ => sign()? };
        before.extend([(id, mine.map(|s| format!("{}:{}", s.0, s.1))), (x, theirs.map(|s| format!("{}:{}", s.0, s.1)))]);
        // those already joined to this one by hand come along
        if let Some((_, old)) = mine.filter(|s| s.1 != t) {
            for (i, f) in c.prepare("SELECT id, opera_fissa FROM main.libri WHERE opera_fissa IN ('unita:' || ?1, 'sola:' || ?1) AND id <> ?2")?.query_map(params![old, id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()? {
                set(i, Some(format!("{}:{t}", f.split(':').next().unwrap_or("unita"))))?;
                before.push((i, Some(f)));
            }
        }
        set(id, Some(format!("{}:{t}", mine.map_or("unita", |s| s.0))))?;
        set(x, Some(format!("{}:{t}", theirs.map_or("unita", |s| s.0))))?;
    } else if b["sola"] == true {
        before.push((id, now(id)?));
        set(id, Some(format!("sola:{}", sign()?)))?;
    } else {
        return Err(Error::new(422, "Dati non validi."));
    }
    let mut v = editions(c, id)?;
    v["prima"] = before.into_iter().map(|(i, f)| json!({ "id": i, "opera_fissa": f })).collect();
    Ok(v)
}
