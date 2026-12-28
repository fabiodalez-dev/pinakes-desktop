//! What is left to put in order: guessed editions, gaps, the same item written down twice.
use crate::{catalog, db, Error, Res};
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// For so many days a catalogue that had nothing is not asked again about the same item.
const REST: i64 = 30;
const APART: &str = "non_doppioni";

/// Items with a gap a catalogue could fill: of the kinds made at home, only those that have an ISBN. Those asked lately are only counted, unless `all`.
pub fn incomplete(c: &Connection, all: bool) -> Res<Value> {
    // a film without votes is one more thing to fill, for who has the key that reads them
    let votes = db::setting(c, "omdb_key")?.is_some_and(|k| !k.is_empty()) && !crate::services::is_off(&db::setting(c, crate::services::OFF)?.unwrap_or_default(), "omdb");
    let since = (chrono::Local::now().date_naive() - chrono::Duration::days(REST)).to_string();
    let v: Vec<(i64, bool)> = c.prepare("SELECT id, coalesce(cercato_il > ?1, 0) FROM libri l WHERE deleted_at IS NULL AND tipo_media IN (SELECT codice FROM tipi WHERE di_serie = 1 OR instr(mostra, 'isbn') > 0) AND ((?2 AND tipo_media = 'dvd' AND NOT EXISTS (SELECT 1 FROM valutazioni v WHERE v.libro_id = l.id)) OR copertina IS NULL OR anno_pubblicazione IS NULL OR titolo IN (isbn13, isbn10, ean) OR (descrizione IS NULL AND tracce IS NULL) OR NOT EXISTS (SELECT 1 FROM libri_autori WHERE libro_id = l.id) OR NOT EXISTS (SELECT 1 FROM libri_editori WHERE libro_id = l.id)) ORDER BY id")?
        .query_map(params![since, votes], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let ids: Vec<i64> = v.iter().filter(|x| all || !x.1).map(|x| x.0).collect();
    Ok(json!({ "recenti": v.len() - ids.len(), "ids": ids }))
}

/// The catalogues said all they know about this item today.
pub fn asked(c: &Connection, id: i64) -> Res<()> {
    c.execute("UPDATE main.libri SET cercato_il = ? WHERE id = ?", params![catalog::today(), id])?;
    Ok(())
}

struct Card { id: i64, key: (String, String, String), codes: [Option<String>; 2], volume: Option<String>, edition: [Option<String>; 5], work: Option<String> }

/// Two records with the same title, author and kind, unless a code or a volume number tells them apart, or the person
/// said that one of them is another work.
fn alike(a: &Card, b: &Card, apart: &BTreeSet<(i64, i64)>) -> bool {
    let differ = |x: &Option<String>, y: &Option<String>| matches!((x, y), (Some(x), Some(y)) if x != y);
    let said = |x: &Card| x.work.as_deref().and_then(|w| w.split_once(':')).map(|(m, t)| (m == "sola", t.to_string()));
    let parted = match (said(a), said(b)) { (Some((true, t)), o) | (o, Some((true, t))) => o.is_none_or(|o| o.1 != t), _ => false };
    a.key == b.key && !parted && !differ(&a.codes[0], &b.codes[0]) && !differ(&a.codes[1], &b.codes[1]) && !differ(&a.volume, &b.volume) && !apart.contains(&(a.id.min(b.id), a.id.max(b.id)))
}
/// Alike, and printed by somebody else, in another year, language or form: two editions of a work, not one item twice.
fn editions(a: &Card, b: &Card) -> bool { a.edition.iter().zip(&b.edition).any(|(x, y)| matches!((x, y), (Some(x), Some(y)) if x != y)) }

fn apart(c: &Connection) -> Res<BTreeSet<(i64, i64)>> {
    Ok(db::setting(c, APART)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn doubles(c: &Connection) -> Res<Vec<Vec<i64>>> { Ok(twins(c)?.0) }

/// Groups of records, each by its ids.
type Groups = Vec<Vec<i64>>;

/// The records that look like one item written twice, and those that look like one work in several editions and of
/// which the person has not said yet whether they are.
fn twins(c: &Connection) -> Res<(Groups, Groups)> {
    let same = "ordine_titolo, ordine_autore, tipo_media";
    let v: Vec<Card> = c.prepare(&format!("SELECT id, {same}, coalesce(isbn13, isbn10), coalesce(ean, isbn13), nullif(trim(numero_serie), ''), (SELECT group_concat(editore_id) FROM (SELECT editore_id FROM libri_editori WHERE libro_id = libri.id ORDER BY editore_id)),
            CAST(anno_pubblicazione AS TEXT), nullif(lower(trim(lingua)), ''), nullif(lower(trim(edizione)), ''), nullif(lower(trim(formato)), ''), opera_fissa
            FROM libri WHERE deleted_at IS NULL AND ({same}) IN (SELECT {same} FROM libri WHERE deleted_at IS NULL AND ordine_titolo <> '' GROUP BY 1, 2, 3 HAVING count(*) > 1) ORDER BY {same}, id"))?
        .query_map([], |r| Ok(Card { id: r.get(0)?, key: (r.get(1)?, r.get(2)?, r.get(3)?), codes: [r.get(4)?, r.get(5)?], volume: r.get(6)?, edition: [r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?], work: r.get(12)? }))?.collect::<Result<_, _>>()?;
    let no = apart(c)?;
    let mut out: Vec<Vec<&Card>> = vec![];
    for x in &v {
        // in a group everyone is like everyone else
        match out.iter_mut().rev().take_while(|g| g[0].key == x.key).find(|g| g.iter().all(|y| alike(x, y, &no))) {
            Some(g) => g.push(x),
            None => out.push(vec![x]),
        }
    }
    let ids = |g: &[&Card]| g.iter().map(|x| x.id).collect::<Vec<_>>();
    let (mut twice, mut works) = (vec![], vec![]);
    for g in out.into_iter().filter(|g| g.len() > 1) {
        let mut items: Vec<Vec<&Card>> = vec![];
        for x in &g {
            match items.iter_mut().find(|i| i.iter().all(|y| !editions(x, y))) { Some(i) => i.push(x), None => items.push(vec![x]) }
        }
        // once they are joined by hand the question has its answer
        if items.len() > 1 && !(g[0].work.is_some() && g.iter().all(|x| x.work.as_deref().and_then(|w| w.split_once(':')).map(|w| w.1) == g[0].work.as_deref().and_then(|w| w.split_once(':')).map(|w| w.1))) { works.push(ids(&g)); }
        twice.extend(items.iter().filter(|i| i.len() > 1).map(|i| ids(i)));
    }
    Ok((twice, works))
}

/// These are not the same item: they are not proposed together again.
pub fn keep_apart(c: &Connection, ids: &[i64]) -> Res<()> {
    let mut no = apart(c)?;
    for a in ids { for b in ids { if a < b { no.insert((*a, *b)); } } }
    // numbers are never used again, so the pairs of items that are gone only take room
    let here: BTreeSet<i64> = c.prepare("SELECT id FROM libri")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    no.retain(|(a, b)| here.contains(a) && here.contains(b));
    db::set_setting(c, APART, &serde_json::to_string(&no)?)
}

/// What the page shows: how many items for each thing to do, and the doubles in full.
pub fn overview(c: &Connection) -> Res<Value> {
    let n = |w: &str| -> Res<i64> { Ok(c.query_row(&format!("SELECT count(*) FROM libri WHERE deleted_at IS NULL AND {w}"), [], |r| r.get(0))?) };
    let (groups, works) = twins(c)?;
    let show = |g: &[Vec<i64>]| g.iter().take(50).map(|g| g.iter().map(|i| catalog::get(c, *i)).collect::<Res<Vec<_>>>()).collect::<Res<Vec<_>>>();
    let shown = show(&groups)?;
    let gaps = incomplete(c, false)?;
    Ok(json!({
        "da_ricontrollare": n("da_ricontrollare = 1 AND is_desiderata = 0")?, "senza_copertina": n("copertina IS NULL AND is_desiderata = 0")?, "senza_posizione": n("posizione_id IS NULL AND is_desiderata = 0")?,
        "incompleti": gaps["ids"].as_array().map_or(0, |v| v.len()), "recenti": gaps["recenti"], "doppioni": groups.len(), "gruppi": shown, "edizioni": works.len(), "gruppi_edizioni": show(&works)?,
    }))
}

/// Makes one item of several: `keep` takes what it lacks, the loans and the readings of the others, which go to the bin.
/// Gives the cover to copy, when the one kept has none. The caller owns the transaction.
pub fn merge(c: &Connection, keep: i64, others: &[i64], copies: Option<i64>) -> Res<Option<String>> {
    // what the one kept takes from the others is told in its history
    crate::story::from("fusione");
    crate::story::around(c, keep, || merged(c, keep, others, copies))
}
fn merged(c: &Connection, keep: i64, others: &[i64], copies: Option<i64>) -> Res<Option<String>> {
    let mine = catalog::get(c, keep)?;
    if others.is_empty() || others.contains(&keep) { return Err(Error::new(422, "Scegli almeno due schede da unire.")); }
    let others = others.iter().map(|i| catalog::get(c, *i)).collect::<Res<Vec<_>>>()?;
    if others.iter().any(|o| o["tipo_media"] != mine["tipo_media"]) { return Err(Error::new(422, "Un libro e un disco non si possono unire.")); }
    let empty = |v: &Value| v.is_null() || *v == "" || v.as_array().is_some_and(|a| a.is_empty());
    let mut set = Map::new();
    let has = |set: &Map<String, Value>, k: &str| !empty(set.get(k).unwrap_or(&mine[k]));
    let going = crate::diary::unwritten(c, keep)?;
    for o in &others {
        // fields that only make sense together are taken together
        for group in [&["isbn10", "isbn13"][..], &["date_started", "date_read"], &["collana_id", "numero_serie"]] {
            // the days of a reading that ended come with its diary: they are not of the one going on here, of which nothing is written
            if group[0] == "date_started" && going.is_some() && o["stato_lettura"] != "in_lettura" { continue; }
            if !group.iter().any(|k| has(&set, k)) { for k in group { set.insert(k.to_string(), o[*k].clone()); } }
        }
        for k in ["sottotitolo", "ean", "issn", "anno_pubblicazione", "lingua", "original_languages", "edizione", "luogo_pubblicazione", "numero_pagine", "genere_id", "classificazione_dewey", "formato",
            "descrizione", "parole_chiave", "posizione_id", "prezzo", "value", "data_acquisizione", "from_where", "tipo_acquisizione", "condition_lt", "peso", "dimensioni", "pagina_corrente", "rating", "review", "private_comment",
            "proprietario", "dedica", "durata_minuti", "interpreti", "sottotitoli", "classificazione_eta", "codice_regione", "tracce", "numero_catalogo", "paese", "piattaforma", "giocatori", "personaggi", "arco", "autori", "editori"] {
            if !has(&set, k) && !empty(&o[k]) { set.insert(k.into(), o[k].clone()); }
        }
        // a page or a percentage: the number goes with what it counts
        if mine["pagina_corrente"].is_null() && set.get("pagina_corrente") == Some(&o["pagina_corrente"]) && !set.contains_key("avanzamento_in") { set.insert("avanzamento_in".into(), o["avanzamento_in"].clone()); }
        for (k, v) in o["identificatori"].as_object().into_iter().flatten() {
            if mine["identificatori"][k].is_null() && set.get("identificatori").is_none_or(|s| s[k].is_null()) { set.entry("identificatori").or_insert(json!({}))[k] = v.clone(); }
        }
        for k in ["preferito", "firmata", "non_prestare", "non_pubblicare", "desidera"] { if o[k] == 1 { set.insert(k.into(), json!(1)); } }
        if set.get("stato_lettura").unwrap_or(&mine["stato_lettura"]) == "da_leggere" { set.insert("stato_lettura".into(), o["stato_lettura"].clone()); }
    }
    let all = || std::iter::once(&mine).chain(&others);
    // from whom one of them was kept, for its tags or its age, the one that is left is kept too
    let held = crate::readers::held(c, &all().filter_map(|b| b["id"].as_i64()).collect::<Vec<_>>())?;
    let owned = all().any(|b| b["is_desiderata"] == 0);
    for o in &others {
        let id = o["id"].as_i64();
        // the same highlight of a reader may have come into both: the one that moves is from now on a row like any other
        c.execute("UPDATE main.appunti SET origine = NULL WHERE libro_id = ?2 AND origine IN (SELECT origine FROM main.appunti WHERE libro_id = ?1)", params![keep, id])?;
        for t in ["prestiti", "letture", "sedute", "appunti", "foto", "allegati", "digitali", "invii", "richieste"] { c.execute(&format!("UPDATE main.{t} SET libro_id = ? WHERE libro_id = ?"), params![keep, id])?; }
        // who waited for both waits once
        crate::loans::join(c, "libro_id", id.unwrap_or(0), keep)?;
        // the votes are of the film: they follow it only when both are the same one
        if mine["identificatori"]["imdb"].is_null() || mine["identificatori"]["imdb"] == o["identificatori"]["imdb"] {
            c.execute("UPDATE OR IGNORE main.valutazioni SET libro_id = ? WHERE libro_id = ?", params![keep, id])?;
        }
        crate::exemplars::moved(c, id.unwrap_or(0), keep)?;
        crate::readers::moved(c, id.unwrap_or(0), keep)?;
        c.execute("INSERT OR IGNORE INTO main.libri_collane SELECT ?1, collana_id, numero_serie FROM libri_collane WHERE libro_id = ?2", params![keep, id])?;
        c.execute("INSERT OR IGNORE INTO main.libri_collane SELECT ?1, collana_id, numero_serie FROM libri WHERE id = ?2 AND collana_id IS NOT NULL", params![keep, id])?;
        c.execute("INSERT OR IGNORE INTO main.raccolte_libri SELECT raccolta_id, ?1, ordine, nota FROM raccolte_libri WHERE libro_id = ?2", params![keep, id])?;
        for t in ["libri_tag (libro_id, tag_id) SELECT ?1, tag_id FROM libri_tag", "campi_valori (libro_id, campo_id, valore) SELECT ?1, campo_id, valore FROM campi_valori"] { c.execute(&format!("INSERT OR IGNORE INTO main.{t} WHERE libro_id = ?2"), params![keep, id])?; }
        // what the person said of the work of the one that goes is said of the one that stays
        c.execute("UPDATE main.libri SET opera_fissa = (SELECT opera_fissa FROM main.libri WHERE id = ?2) WHERE id = ?1 AND opera_fissa IS NULL", params![keep, id])?;
        catalog::delete(c, id.unwrap_or(0))?;
    }
    set.insert("is_desiderata".into(), json!(!owned as i64));
    let most = all().filter_map(|b| b["copie_totali"].as_i64()).max().unwrap_or(1);
    set.insert("copie_totali".into(), json!(copies.unwrap_or(most).max(catalog::open_loans(c, keep)?).max(1)));
    catalog::save(c, Some(keep), &Value::Object(set))?;
    if c.query_row("SELECT EXISTS (SELECT 1 FROM letture WHERE libro_id = ?)", [keep], |r| r.get(0))? { crate::diary::show(c, keep, going.as_deref())?; }
    held.stay(c, keep)?;
    let mut extra = Map::new();
    for b in others.iter().rev().chain([&mine]) { extra.extend(b["extra"].as_object().cloned().unwrap_or_default()); }
    if !extra.is_empty() { c.execute("UPDATE main.libri SET extra = ? WHERE id = ?", params![Value::Object(extra).to_string(), keep])?; catalog::reindex(c, keep)?; }
    Ok(if mine["copertina"].is_null() { others.iter().find_map(|o| o["copertina"].as_str().map(String::from)) } else { None })
}
