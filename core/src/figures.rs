//! The figures of the collection and of the loans. Every number goes with the question that gave it (`q`): the same
//! filter the lists use, so that a click finds exactly as many things as the number said.
use crate::{catalog::{self, rows, today}, collections, exchange, history, loans, Reply, Req, Res};
use rusqlite::{params_from_iter, types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

/// What a record does not say, each a filter of the lists too.
pub const GAPS: &[(&str, &str)] = &[
    // a record or a film has no ISBN: it is not missing
    ("senza_isbn", "l.tipo_media IN ('libro','fumetto','audiolibro') AND l.isbn10 IS NULL AND l.isbn13 IS NULL AND l.ean IS NULL"),
    ("senza_autore", "NOT EXISTS (SELECT 1 FROM libri_autori x WHERE x.libro_id = l.id)"),
    ("senza_editore", "NOT EXISTS (SELECT 1 FROM libri_editori x WHERE x.libro_id = l.id)"),
    ("senza_anno", "l.anno_pubblicazione IS NULL"),
    ("senza_genere", "l.genere_id IS NULL"),
    ("senza_lingua", "coalesce(l.lingua, '') = ''"),
    ("senza_dewey", "coalesce(l.classificazione_dewey, '') = ''"),
    ("senza_descrizione", "coalesce(l.descrizione, '') = ''"),
];
/// The day an item came into the house. `created_at` is the time of Greenwich: the day is the one of this house.
pub const CAME: &str = "coalesce(nullif(l.data_acquisizione, ''), date(l.created_at, 'localtime'))";
/// What was paid for an item: its first copy, and the others that say their price.
pub const PAID: &str = "(coalesce((SELECT k.prezzo FROM copie k WHERE k.libro_id = l.id ORDER BY k.numero LIMIT 1), l.prezzo, 0) + coalesce((SELECT sum(k.prezzo) FROM copie k WHERE k.libro_id = l.id AND k.numero > (SELECT min(numero) FROM copie WHERE libro_id = l.id)), 0))";
const WORTH: &str = "(SELECT sum(coalesce(k.prezzo, l.value, l.prezzo)) FROM copie k WHERE k.libro_id = l.id AND k.stato <> 'persa')";

fn asked(r: &Req, keep: &[&str], more: &[(&str, &str)]) -> Req {
    let mut query: HashMap<String, String> = r.query.iter().filter(|(k, _)| keep.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in more { query.insert(k.to_string(), v.to_string()); }
    Req { method: String::new(), path: String::new(), query, body: vec![] }
}
/// The first and the last day of "2025" or of "2025-03".
fn span(s: &str) -> (String, String) {
    if s.len() == 4 { return (format!("{s}-01-01"), format!("{s}-12-31")); }
    let last = chrono::NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").ok().and_then(|d| d.checked_add_months(chrono::Months::new(1))).and_then(|d| d.pred_opt());
    (format!("{s}-01"), last.map_or(format!("{s}-31"), |d| d.format("%Y-%m-%d").to_string()))
}
/// The longest rows of a list, and how many there were.
fn top(mut v: Vec<Value>, n: usize) -> Value {
    let all = v.len();
    v.truncate(n);
    json!({ "righe": v, "in_tutto": all })
}

/// The collection, or what came in between two days, or one kind of things.
pub fn collection(c: &Connection, r: &Req) -> Res<Value> {
    let r = asked(r, &["entrati_da", "entrati_a", "media"], &[("desiderata", "0")]);
    let (w, p) = catalog::filter(c, &r)?;
    // the items a filter finds, on top of the period
    let with = |k: &str| -> Res<i64> { let (w, p) = catalog::filter(c, &asked(&r, &["entrati_da", "entrati_a", "media", "desiderata"], &[(k, "1")]))?; Ok(c.query_row(&format!("SELECT count(*) FROM libri l {w}"), params_from_iter(&p), |x| x.get(0))?) };
    let group = |what: &str, join: &str, more: &str| rows(c, &format!("SELECT {what}, count(DISTINCT l.id) AS n FROM libri l {join} {w} GROUP BY 1 {more}"), &p);
    let ask = |mut l: Vec<Value>, k: &str| { for x in &mut l { x["q"] = json!({ k: x["id"] }); } l };
    // what the records do not say, each counted once: the ones the filter of the lists words with GAPS in one reading
    let mut silent: HashMap<&str, i64> = GAPS.iter().map(|g| g.0).zip(c.query_row(&format!("SELECT {} FROM libri l {w}", GAPS.iter().map(|g| format!("coalesce(sum({}), 0)", g.1)).collect::<Vec<_>>().join(", ")), params_from_iter(&p), |x| (0..GAPS.len()).map(|i| x.get(i)).collect::<Result<Vec<i64>, _>>())?).collect();
    for k in ["senza_copertina", "senza_posizione", "da_ricontrollare"] { silent.insert(k, with(k)?); }
    // the ones that do not say it close the list, so that the rows make the whole
    let rest = |mut l: Value, k: &str| { if silent[k] > 0 { l["senza"] = json!({ "n": silent[k], "q": { k: 1 } }); } l };

    let locale = crate::db::setting(c, "lingua")?.unwrap_or_default();
    let mut dewey = group("substr(l.classificazione_dewey, 1, 1) AS classe", "", "HAVING classe GLOB '[0-9]' ORDER BY 1")?;
    for x in &mut dewey { let k = format!("{}00", x["classe"].as_str().unwrap_or("0")); x["nome"] = json!(format!("{k} {}", crate::dewey::name(&k, &locale).unwrap_or_default()).trim()); x["q"] = json!({ "dewey": k }); }
    let mut tongues: BTreeMap<String, i64> = Default::default();
    for l in rows(c, &format!("SELECT l.lingua AS nome, count(*) AS n FROM libri l {w} AND l.lingua <> '' GROUP BY 1"), &p)? { for one in l["nome"].as_str().unwrap_or("").split(", ") { *tongues.entry(one.into()).or_default() += l["n"].as_i64().unwrap_or(0); } }
    let mut tongues: Vec<Value> = tongues.into_iter().map(|(k, n)| json!({ "nome": k, "n": n, "q": { "lingua": k } })).collect();
    tongues.sort_by_key(|x| -x["n"].as_i64().unwrap_or(0));
    let mut decades = group("l.anno_pubblicazione / 10 * 10 AS decennio", "", "HAVING decennio >= 0 ORDER BY 1")?;
    for x in &mut decades { let y = x["decennio"].as_i64().unwrap_or(0); x["nome"] = json!(format!("{y}–{}", y + 9)); x["q"] = json!({ "anno_da": y, "anno_a": y + 9 }); }
    // what an item cost, what it is worth and the day it came are worked out once for each, then counted in three ways
    let money = rows(c, &format!("WITH t AS MATERIALIZED (SELECT {CAME} AS giorno, {PAID} AS pagato, {WORTH} AS valore, (SELECT count(*) FROM copie k WHERE k.libro_id = l.id AND k.stato <> 'persa') AS copie, l.numero_pagine AS pagine, l.rating AS voto FROM libri l {w}) \
        SELECT 0 AS parte, NULL AS nome, count(*) AS n, round(coalesce(sum(pagato), 0), 2) AS speso, coalesce(sum(pagato > 0), 0) AS con_prezzo, coalesce(sum(copie), 0) AS copie, coalesce(sum(pagine), 0) AS pagine, round(coalesce(sum(valore), 0), 2) AS valore, round(avg(voto), 2) AS voto, count(voto) AS votati FROM t \
        UNION ALL SELECT 4, substr(giorno, 1, 4), count(*), round(sum(pagato), 2), sum(pagato > 0), NULL, NULL, NULL, NULL, NULL FROM t GROUP BY 2 \
        UNION ALL SELECT 7, substr(giorno, 1, 7), count(*), round(sum(pagato), 2), sum(pagato > 0), NULL, NULL, NULL, NULL, NULL FROM t GROUP BY 2 ORDER BY 1, 2"), &p)?;
    let when = |len: i64| -> Vec<Value> { money.iter().filter(|x| x["parte"] == len).map(|x| { let (a, z) = span(x["nome"].as_str().unwrap_or("")); json!({ "nome": x["nome"], "n": x["n"], "speso": x["speso"], "con_prezzo": x["con_prezzo"], "q": { "entrati_da": a, "entrati_a": z } }) }).collect() };
    let all = &money[0];
    let mut gaps: Vec<Value> = ["senza_copertina", "senza_posizione", "da_ricontrollare"].into_iter().chain(GAPS.iter().map(|g| g.0)).map(|k| json!({ "id": k, "n": silent[k], "q": { k: 1 } })).collect();
    gaps.sort_by_key(|x| -x["n"].as_i64().unwrap_or(0));
    Ok(json!({
        "totali": json!({ "titoli": all["n"], "copie": all["copie"], "pagine": all["pagine"], "valore": all["valore"], "speso": all["speso"], "con_prezzo": all["con_prezzo"], "voto": all["voto"], "votati": all["votati"] }),
        "tipi": top(ask(group("l.tipo_media AS id, l.tipo_media AS nome", "", "ORDER BY n DESC, 1")?, "media"), 40),
        "stati": top(ask(group("l.stato_lettura AS id, l.stato_lettura AS nome", "", "ORDER BY n DESC, 1")?, "stato"), 9),
        "generi": rest(top(ask(group("t.root AS id, t.nome AS nome", "JOIN (WITH RECURSIVE t(id, root, nome) AS (SELECT id, id, nome FROM generi WHERE parent_id IS NULL UNION ALL SELECT g.id, t.root, t.nome FROM generi g JOIN t ON g.parent_id = t.id) SELECT * FROM t) t ON t.id = l.genere_id", "ORDER BY n DESC, in_ordine(t.nome)")?, "genere"), 12), "senza_genere"),
        "dewey": rest(top(dewey, 10), "senza_dewey"),
        "lingue": rest(top(tongues, 10), "senza_lingua"),
        "decenni": rest(top(decades, 400), "senza_anno"),
        "editori": rest(top(ask(group("e.id AS id, e.nome AS nome", "JOIN libri_editori j ON j.libro_id = l.id JOIN editori e ON e.id = j.editore_id", "ORDER BY n DESC, in_ordine(e.nome)")?, "editore"), 10), "senza_editore"),
        // a translator is not among the authors; of an author all the items count, as in the list
        "autori": rest(top(ask(group("a.id AS id, coalesce(nullif(a.pseudonimo, ''), a.nome) AS nome", "JOIN libri_autori j ON j.libro_id = l.id JOIN autori a ON a.id = j.autore_id", "HAVING max(j.ruolo IN ('principale', 'co-autore')) ORDER BY n DESC, in_ordine(a.nome)")?, "autore"), 10), "senza_autore"),
        // where things lie, not the rooms around
        "scaffali": rest(top(ask(group("s.id AS id, s.percorso AS nome", "JOIN (SELECT id AS libro_id, posizione_id AS p FROM libri WHERE posizione_id IS NOT NULL UNION SELECT libro_id, posizione_id FROM copie WHERE posizione_id IS NOT NULL) j ON j.libro_id = l.id JOIN posizioni s ON s.id = j.p", "ORDER BY n DESC, in_ordine(s.percorso)")?, "posto"), 12), "senza_posizione"),
        "arrivi_anno": when(4), "arrivi_mese": when(7),
        "schede": gaps,
        "collane": collections::every_series(c)?.into_iter().filter(|x| x["libri"] != 0).map(|x| json!({ "id": x["id"], "nome": x["nome"], "in_casa": x["in_casa"], "finiti": x["finiti"], "presenti": x["presenti"], "numeri": x["numeri"], "stima_fino_a": x["stima_fino_a"], "numeri_stimati": x["numeri_stimati"], "parziale": x["parziale"], "mancano": x["mancano_n"], "conclusa": x["conclusa"] })).collect::<Vec<_>>(),
    }))
}

/// The loans, or the ones that went out between two days.
pub fn lending(c: &Connection, r: &Req) -> Res<Value> {
    let r = asked(r, &["dal", "al", "media"], &[]);
    let (w, p) = loans::filter(&r)?;
    let from = loans::FROM;
    let mut all = vec![Sql::Text(today())];
    all.extend_from_slice(&p);
    let group = |what: &str, k: &str, more: &str| -> Res<Vec<Value>> {
        let mut v = rows(c, &format!("SELECT {what}, count(*) AS n, sum(x.data_restituzione IS NULL) AS fuori {from} {w} {more} GROUP BY 1 ORDER BY n DESC, 2"), &p)?;
        for x in &mut v { x["q"] = json!({ k: x["id"] }); }
        Ok(v)
    };
    let mut months = rows(c, &format!("SELECT substr(x.data_prestito, 1, 7) AS nome, count(*) AS n {from} {w} GROUP BY 1 ORDER BY 1"), &p)?;
    for x in &mut months { let (a, z) = span(x["nome"].as_str().unwrap_or("")); x["q"] = json!({ "dal": a, "al": z }); }
    Ok(json!({
        "totali": rows(c, &format!("SELECT count(*) AS n, coalesce(sum(x.data_restituzione IS NULL), 0) AS aperti, coalesce(sum(x.data_restituzione IS NULL AND x.data_scadenza < ?1), 0) AS scaduti, coalesce(sum(x.data_restituzione IS NOT NULL), 0) AS chiusi, coalesce(sum(x.data_restituzione > x.data_scadenza), 0) AS tardi, \
            round(avg(CASE WHEN x.data_restituzione IS NOT NULL THEN julianday(x.data_restituzione) - julianday(x.data_prestito) END), 1) AS durata, count(DISTINCT coalesce(x.persona_id, x.persona)) AS persone, count(DISTINCT x.libro_id) AS titoli, coalesce(sum((SELECT count(*) FROM rinnovi n WHERE n.prestito_id = x.id)), 0) AS rinnovi {from} {w}"), &all)?[0],
        "mesi": months,
        "titoli": top(group("x.libro_id AS id, l.titolo AS nome", "libro", "")?, 10),
        "persone": top(group("x.persona_id AS id, pe.nome AS nome", "persona", "AND x.persona_id IS NOT NULL")?, 10),
        "tipi": top(group("l.tipo_media AS id, l.tipo_media AS nome", "media", "")?, 40),
    }))
}

/// All the numbers of the page on one sheet: section, entry, number, money.
pub fn export(c: &Connection, r: &Req) -> Res<Reply> {
    const HEAD: [&str; 4] = ["sezione", "voce", "numero", "importo"];
    let (a, l, y) = (collection(c, r)?, lending(c, &asked(r, &["media"], &[("dal", r.q("entrati_da")), ("al", r.q("entrati_a"))]))?, catalog::stats(c, 0)?);
    let s = |v: &Value| match v { Value::Null => String::new(), Value::String(s) => s.clone(), n => n.to_string() };
    let mut out: Vec<Vec<String>> = vec![];
    let mut put = |k: &str, name: String, n: &Value, money: &Value| out.push(vec![k.into(), name, s(n), s(money)]);
    for (k, v) in [("collezione", &a["totali"]), ("prestiti", &l["totali"])] {
        for (n, x) in v.as_object().into_iter().flatten() { if ["valore", "speso"].contains(&n.as_str()) { put(k, n.clone(), &Value::Null, x); } else { put(k, n.clone(), x, &Value::Null); } }
    }
    for (v, keys) in [(&a, &["tipi", "stati", "generi", "dewey", "lingue", "decenni", "editori", "autori", "scaffali"][..]), (&l, &["titoli", "persone", "tipi"])] {
        for k in keys {
            let k_ = if std::ptr::eq(v, &l) { format!("prestiti_{k}") } else { k.to_string() };
            for x in v[*k]["righe"].as_array().into_iter().flatten() { put(&k_, s(&x["nome"]), &x["n"], &Value::Null); }
            if !v[*k]["senza"].is_null() { put(&k_, "-".into(), &v[*k]["senza"]["n"], &Value::Null); }
        }
    }
    for k in ["arrivi_anno", "arrivi_mese"] { for x in a[k].as_array().into_iter().flatten() { put(k, s(&x["nome"]), &x["n"], &x["speso"]); } }
    for x in l["mesi"].as_array().into_iter().flatten() { put("prestiti_mesi", s(&x["nome"]), &x["n"], &Value::Null); }
    for x in y["letti_anno"].as_array().into_iter().flatten() { put("letture_anno", s(&x["anno"]), &x["n"], &Value::Null); }
    for x in a["schede"].as_array().into_iter().flatten() { put("schede", s(&x["id"]), &x["n"], &Value::Null); }
    for x in a["collane"].as_array().into_iter().flatten() { put("collane_in_casa", s(&x["nome"]), &x["in_casa"], &Value::Null); put("collane_mancano", s(&x["nome"]), &x["mancano"], &Value::Null); }
    let name = format!("pinakes-statistiche-{}", today());
    if r.q("formato") == "xlsx" { return Ok(Reply::File { name: name + ".xlsx", mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".into(), bytes: history::book("Statistiche", &HEAD, &out)? }); }
    Ok(Reply::File { name: name + ".csv", mime: "text/csv; charset=utf-8".into(), bytes: exchange::write(b';', &HEAD, out)? })
}

/// A shareable period. Readings are events, jackets are distinct titles. Never
/// send private notes or excluded titles to the image composer.
pub fn review(c: &Connection, r: &Req) -> Res<Value> {
    let (a, z) = (r.q("dal"), r.q("al"));
    if !catalog::is_date(a) || !catalog::is_date(z) || a > z {
        return Err(crate::Error::new(422, "Data non valida."));
    }
    let period = [Sql::Text(a.into()), Sql::Text(z.into()), Sql::Text(r.q("media").into())];
    let visible = "l.deleted_at IS NULL AND l.non_pubblicare=0 AND l.is_desiderata=0
        AND (?3='' OR l.tipo_media=?3)";
    let read = format!("FROM letture x JOIN libri l ON l.id=x.libro_id WHERE {visible}
        AND x.abbandonata=0 AND x.fine BETWEEN ?1 AND ?2");
    let added = format!("FROM libri l WHERE {visible} AND {CAME} BETWEEN ?1 AND ?2");
    let sessions = format!("FROM sedute s JOIN libri l ON l.id=s.libro_id WHERE {visible}
        AND s.giorno BETWEEN ?1 AND ?2");
    let totals = rows(c, &format!("SELECT count(*) AS letture, count(DISTINCT l.id) AS titoli,
        (SELECT count(*) {added}) AS arrivi, (SELECT coalesce(sum(s.minuti),0) {sessions}) AS minuti,
        (SELECT coalesce(sum(s.pagine),0) {sessions}) AS pagine {read}"), &period)?;
    if r.q("solo_totali") == "1" {
        return Ok(json!({"totali":totals[0]}));
    }
    let book = "l.id, l.titolo, l.tipo_media, l.copertina,
        (SELECT a.nome FROM libri_autori la JOIN autori a ON a.id=la.autore_id
        WHERE la.libro_id=l.id ORDER BY la.ordine, a.id LIMIT 1) AS autore";
    let finished = rows(c, &format!("SELECT {book}, max(x.fine) AS data, count(*) AS volte
        {read} GROUP BY l.id ORDER BY data DESC, l.id DESC"), &period)?;
    let arrivals = rows(c, &format!("SELECT {book}, {CAME} AS data {added} ORDER BY data DESC, l.id DESC"), &period)?;
    let quotes = rows(c, &format!("SELECT {book}, n.id AS appunto, n.testo, n.pagina, n.quando AS data
        FROM appunti n JOIN libri l ON l.id=n.libro_id WHERE {visible} AND n.citazione=1
        AND n.lettore_id IS ?4 AND n.quando BETWEEN ?1 AND ?2 ORDER BY n.quando DESC, n.id DESC"),
        &[period[0].clone(), period[1].clone(), period[2].clone(), crate::readers::id().map_or(Sql::Null, Sql::Integer)])?;
    Ok(json!({"totali":totals[0], "letti":finished, "arrivi":arrivals, "citazioni":quotes}))
}
