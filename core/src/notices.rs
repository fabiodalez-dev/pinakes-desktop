//! What there is to say today: a loan about to come back or late, something to give back, somebody whose turn has come,
//! a subscription at its end, issues that did not arrive. Worked out again each time it is asked, so nothing stays in a
//! list after it was put right; `avvisi` keeps only what the system was told and what the person set aside.
//! The clock is always given: nothing here asks what time it is.
use crate::{catalog::rows, db, emeroteca, loans, releases, words::Words, Error, Res};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// The settings: the system is told (of this computer: `exchange::KEYS`), which kinds, how many days before, from what hour.
pub const ON: &str = "avvisi";
pub const KINDS_KEY: &str = "avvisi_tipi";
pub const AHEAD: &str = "avvisi_anticipo";
pub const HOUR: &str = "avvisi_ora";
/// More than these at once are told to the system as one.
pub const MOST: usize = 3;
/// What is no longer true is forgotten after these days: not at once, or a date moved and put back would be said twice.
const KEPT: i64 = 90;

/// The day a round of notices is worked out for.
pub struct Day<'a> { c: &'a Connection, w: &'a Words, now: NaiveDateTime, today: NaiveDate, ahead: i64 }

/// A kind of notice. To add one: a function that finds its notices, and a line in `KINDS`. The list, the page, the
/// choices in the settings and what the system is told follow by themselves.
pub struct Kind {
    /// Written in the keys and in `avvisi_tipi`: never changed afterwards.
    pub id: &'static str,
    /// As the page and the settings call it.
    pub name: fn(&Words) -> String,
    /// Told to the system unless the person says otherwise: `false` for what somebody has to ask for.
    pub on: bool,
    find: fn(&Day) -> Res<Vec<Value>>,
}

pub const KINDS: &[Kind] = &[
    Kind { id: "scadenza", name: |w| w.say("Prestiti in scadenza"), on: true, find: due_loans },
    Kind { id: "scaduto", name: |w| w.say("Prestiti scaduti"), on: true, find: late_loans },
    Kind { id: "rendere", name: |w| w.say("Da restituire ad altri"), on: true, find: borrowed },
    Kind { id: "prenotazione", name: |w| w.say("Prenotazioni pronte"), on: true, find: bookings },
    Kind { id: "abbonamento", name: |w| w.say("Abbonamenti in scadenza"), on: true, find: subscriptions },
    Kind { id: "fascicolo", name: |w| w.say("Fascicoli non arrivati"), on: true, find: issues },
    Kind { id: "copia", name: |w| w.say("Copie di sicurezza"), on: true, find: copies },
    Kind { id: "lettura", name: |w| w.say("Meta di lettura del giorno"), on: true, find: reading },
    Kind { id: "novita", name: |w| w.say("Novità di autori e collane seguiti"), on: true, find: new_titles },
    Kind { id: "arrivo", name: |w| w.say("Ordini attesi oggi"), on: true, find: arriving },
    Kind { id: "ritardo", name: |w| w.say("Ordini in ritardo"), on: true, find: late_orders },
];

fn iso(d: NaiveDate) -> Sql { Sql::Text(d.to_string()) }
impl Day<'_> {
    fn until(&self) -> Sql { iso(self.today + Duration::days(self.ahead)) }
    /// «oggi», «domani» or the day: the three sentences of something that is about to happen.
    fn soon(&self, d: NaiveDate, [today, tomorrow, on]: [String; 3]) -> String {
        match (d - self.today).num_days() { 0 => today, 1 => tomorrow, _ => on.replace("{d}", &self.w.day(&d.to_string())) }
    }
    /// The day a thing gone by is said again: the day after, then every seven. A new key each time, so it is new each time.
    fn again(&self, d: NaiveDate) -> NaiveDate { d + Duration::days(1 + ((self.today - d).num_days() - 1) / 7 * 7) }
    /// One notice. Its key is the kind, the id and the day it is about: the same thing on the same day is the same notice.
    fn notice(&self, (kind, id, day): (&str, i64, NaiveDate), title: &Value, text: String, page: String, more: Value) -> Value {
        let mut v = json!({ "chiave": format!("{kind}:{id}:{day}"), "tipo": kind, "titolo": title, "testo": text, "pagina": page, "giorno": day.to_string(), "urgente": false });
        for (k, x) in more.as_object().into_iter().flatten() { v[k] = x.clone(); }
        v
    }
}
fn date(v: &Value) -> Option<NaiveDate> { v.as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()) }
fn name(v: &Value) -> &str { v.as_str().unwrap_or("") }

const LOANS: &str = "SELECT x.id, x.libro_id, x.data_scadenza, coalesce(pe.nome, x.persona) AS persona, l.titolo FROM prestiti x JOIN libri l ON l.id = x.libro_id LEFT JOIN persone pe ON pe.id = x.persona_id \
    WHERE x.data_restituzione IS NULL AND l.deleted_at IS NULL AND x.data_scadenza";

fn due_loans(d: &Day) -> Res<Vec<Value>> {
    Ok(rows(d.c, &format!("{LOANS} BETWEEN ?1 AND ?2 ORDER BY x.data_scadenza, x.id"), &[iso(d.today), d.until()])?.iter().filter_map(|x| {
        let day = date(&x["data_scadenza"])?;
        let text = d.soon(day, [d.w.say("In prestito a {p}: scade oggi."), d.w.say("In prestito a {p}: scade domani."), d.w.say("In prestito a {p}: scade il {d}.")]).replace("{p}", name(&x["persona"]));
        Some(d.notice(("scadenza", x["id"].as_i64()?, day), &x["titolo"], text, format!("/prestiti/{}", x["id"]), json!({ "prestito": x["id"] })))
    }).collect())
}
/// The same meaning of late as the list of the loans: the day after the one it was expected.
fn late_loans(d: &Day) -> Res<Vec<Value>> {
    Ok(rows(d.c, &format!("{LOANS} < ?1 ORDER BY x.data_scadenza, x.id"), &[iso(d.today)])?.iter().filter_map(|x| {
        let day = date(&x["data_scadenza"])?;
        let text = d.w.say("In prestito a {p}: scaduto il {d}.").replace("{p}", name(&x["persona"])).replace("{d}", &d.w.day(&day.to_string()));
        Some(d.notice(("scaduto", x["id"].as_i64()?, d.again(day)), &x["titolo"], text, format!("/prestiti/{}", x["id"]), json!({ "prestito": x["id"] })))
    }).collect())
}
fn borrowed(d: &Day) -> Res<Vec<Value>> {
    Ok(rows(d.c, "SELECT x.id, x.titolo, x.entro, coalesce(pe.nome, x.persona) AS persona FROM presi x LEFT JOIN persone pe ON pe.id = x.persona_id WHERE x.reso IS NULL AND x.entro <= ?1 ORDER BY x.entro, x.id", &[d.until()])?.iter().filter_map(|x| {
        let day = date(&x["entro"])?;
        let (on, text) = if day < d.today { (d.again(day), d.w.say("Di {p}: la restituzione era prevista il {d}.").replace("{d}", &d.w.day(&day.to_string()))) }
            else { (day, d.soon(day, [d.w.say("Di {p}: da restituire oggi."), d.w.say("Di {p}: da restituire domani."), d.w.say("Di {p}: da restituire entro il {d}.")])) };
        Some(d.notice(("rendere", x["id"].as_i64()?, on), &x["titolo"], text.replace("{p}", name(&x["persona"])), "/prestiti/presi".into(), json!({ "preso": x["id"] })))
    }).collect())
}
/// Somebody waits and a copy is at home: said when it happens, whatever the hour. The day is the one the item came
/// back, so that it is said again if it goes out and comes back once more.
fn bookings(d: &Day) -> Res<Vec<Value>> {
    let today = d.today.to_string();
    loans::ready(d.c, &today)?.iter().map(|x| {
        let back: Option<String> = d.c.query_row("SELECT max(data_restituzione) FROM prestiti WHERE libro_id = ?", [x["libro_id"].as_i64()], |r| r.get(0))?;
        let day = [back.as_deref(), x["dal"].as_str(), x["giorno"].as_str()].into_iter().flatten().filter_map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).max().unwrap_or(d.today).min(d.today);
        let mut v = d.notice(("prenotazione", x["id"].as_i64().unwrap_or(0), day), &x["titolo"], d.w.say("{p} aspetta questo titolo: ora è in casa.").replace("{p}", name(&x["persona"])), "/prestiti/attese".into(),
            json!({ "libro": x["libro_id"], "persona_id": x["persona_id"], "persona": x["persona"] }));
        v["urgente"] = json!(true);
        Ok(v)
    }).collect()
}
/// One that is paid by itself needs nobody; one that ended is said once more, the day after.
fn subscriptions(d: &Day) -> Res<Vec<Value>> {
    Ok(rows(d.c, "SELECT s.id, s.testata_id, s.fornitore, s.scadenza, t.titolo FROM emeroteca_abbonamenti s JOIN emeroteca_testate t ON t.id = s.testata_id \
        WHERE s.attivo = 1 AND s.automatico = 0 AND s.scadenza <= ?1 ORDER BY s.scadenza, s.id", &[d.until()])?.iter().filter_map(|x| {
        let day = date(&x["scadenza"])?;
        let (on, text) = if day < d.today { (day + Duration::days(1), d.w.say("Abbonamento con {p}: scaduto il {d}.").replace("{d}", &d.w.day(&day.to_string()))) }
            else { (day, d.soon(day, [d.w.say("Abbonamento con {p}: scade oggi."), d.w.say("Abbonamento con {p}: scade domani."), d.w.say("Abbonamento con {p}: scade il {d}.")])) };
        Some(d.notice(("abbonamento", x["id"].as_i64()?, on), &x["titolo"], text.replace("{p}", name(&x["fornitore"])), "/emeroteca/abbonamenti".into(), json!({ "abbonamento": x["id"], "testata": x["testata_id"] })))
    }).collect())
}
/// A masthead with an issue that was expected and whose day has gone by. The number is the one of «Mancano», which has
/// one meaning everywhere; the day is the one of the last issue that is late, so another one late is another notice.
fn issues(d: &Day) -> Res<Vec<Value>> {
    let (gap, late) = emeroteca::gap_on();
    Ok(rows(d.c, &format!("SELECT t.id, t.titolo, count(*) AS n, max(CASE WHEN {late} THEN coalesce(f.data_pubblicazione, a.anno || '-12-31') END) AS ultimo \
        FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id JOIN emeroteca_testate t ON t.id = a.testata_id WHERE {gap} GROUP BY t.id HAVING ultimo IS NOT NULL ORDER BY t.titolo, t.id"), &[iso(d.today)])?.iter().filter_map(|x| {
        let text = format!("{} {}", d.w.say("Un fascicolo atteso non è arrivato."), d.w.say("Fascicoli che mancano: {n}").replace("{n}", &x["n"].to_string()));
        Some(d.notice(("fascicolo", x["id"].as_i64()?, date(&x["ultimo"])?), &x["titolo"], text, format!("/emeroteca/mancano?testata={}", x["id"]), json!({ "testata": x["id"] })))
    }).collect())
}
/// An author or a series one follows with something new. The day is the one the last of it was found: more found
/// later is another notice, and what was seen, ignored, wished for or bought is no longer counted.
fn new_titles(d: &Day) -> Res<Vec<Value>> {
    Ok(releases::fresh(d.c, &d.today.to_string())?.iter().filter_map(|x| {
        let text = d.w.say("Novità trovate: {n}").replace("{n}", &x["n"].to_string());
        Some(d.notice(("novita", x["id"].as_i64()?, date(&x["giorno"])?), &x["nome"], text, "/novita".into(), json!({ "seguito": x["id"] })))
    }).collect())
}

/// A copy that could not be made or does not read back, and the newest good one grown old (`copies::health`, which
/// has the clock of the computer): said when it is found, then once a week until a copy is good again. One that
/// failed cannot wait for the hour chosen.
fn copies(d: &Day) -> Res<Vec<Value>> {
    let h = crate::copies::health(d.c)?;
    let day = |v: &Value| v.as_str().and_then(|s| NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()).unwrap_or(d.today);
    let (id, since) = match h["stato"].as_str() {
        Some("fallita") => (1, day(&h["quando"])),
        Some("vecchia") => (2, day(&h["ultima"]["fatta"]) + Duration::days(crate::copies::OLD)),
        _ => return Ok(vec![]),
    };
    // said the day it is found, not the day after as what has a date of its own: the same notice for seven days, then a new one
    let since = since.min(d.today);
    let mut v = d.notice(("copia", id, since + Duration::days((d.today - since).num_days() / 7 * 7)), &json!(d.w.say("Copie di sicurezza")), d.w.say(name(&h["avviso"])), "/scambio".into(), json!({}));
    v["urgente"] = json!(id == 1);
    Ok(vec![v])
}

/// The goal of the day not reached yet at the hour somebody chose for it (`reading::reminder`, which says what is
/// left): one notice a day, and it has an hour of its own, so it does not wait for the one of the others.
fn reading(d: &Day) -> Res<Vec<Value>> {
    Ok(crate::reading::reminder(d.c, d.now)?.map(|(_, text)| {
        let mut v = d.notice(("lettura", 0, d.today), &json!(d.w.say("Meta di lettura del giorno")), text, "/".into(), json!({}));
        v["urgente"] = json!(true);
        v
    }).into_iter().collect())
}

fn setting(c: &Connection, k: &str) -> Res<String> { Ok(db::setting(c, k)?.unwrap_or_default()) }
/// How many days before; two when nothing was chosen.
pub fn ahead(c: &Connection) -> Res<i64> { Ok(setting(c, AHEAD)?.parse().ok().filter(|n| (0..=30).contains(n)).unwrap_or(2)) }
/// From what hour the system is told; nine when nothing was chosen.
pub fn hour(c: &Connection) -> Res<NaiveTime> { Ok(NaiveTime::parse_from_str(&setting(c, HOUR)?, "%H:%M").unwrap_or(NaiveTime::from_hms_opt(9, 0, 0).unwrap())) }
/// The kinds the system is told about. `avvisi_tipi` holds only what was chosen, `x` for yes and `-x` for no: a kind
/// added tomorrow is as its own `on` says until somebody chooses.
pub fn wanted(c: &Connection) -> Res<HashSet<&'static str>> {
    let chosen = setting(c, KINDS_KEY)?;
    let said: HashMap<&str, bool> = chosen.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| s.strip_prefix('-').map_or((s, true), |k| (k, false))).collect();
    Ok(KINDS.iter().filter(|k| said.get(k.id).copied().unwrap_or(k.on)).map(|k| k.id).collect())
}
/// What the settings may hold.
pub fn valid(k: &str, v: &str) -> bool {
    match k {
        ON => matches!(v, "" | "1"),
        KINDS_KEY => v.split(',').filter(|s| !s.is_empty()).all(|s| KINDS.iter().any(|k| k.id == s.strip_prefix('-').unwrap_or(s))),
        AHEAD => v.is_empty() || v.parse::<u8>().is_ok_and(|n| n <= 30),
        HOUR => v.is_empty() || v.len() == 5 && NaiveTime::parse_from_str(v, "%H:%M").is_ok(),
        _ => true,
    }
}

fn found(c: &Connection, now: NaiveDateTime) -> Res<Vec<Value>> {
    let w = Words::of(c)?;
    let day = Day { c, w: &w, now, today: now.date(), ahead: ahead(c)? };
    let mut all = vec![];
    for k in KINDS { all.extend((k.find)(&day)?); }
    let said: HashMap<String, (Option<String>, Option<String>)> = c.prepare("SELECT chiave, inviato_il, visto_il FROM avvisi")?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?;
    for v in &mut all {
        let (sent, seen) = said.get(name(&v["chiave"])).cloned().unwrap_or_default();
        v["inviato"] = json!(sent.is_some());
        v["visto"] = json!(seen.is_some());
    }
    Ok(all)
}

/// What there is to say now, kind by kind, with what was already seen marked so.
pub fn list(c: &Connection, now: NaiveDateTime) -> Res<Value> {
    let (w, all, wanted) = (Words::of(c)?, found(c, now)?, wanted(c)?);
    let kinds: Vec<Value> = KINDS.iter().map(|k| json!({ "id": k.id, "nome": (k.name)(&w), "acceso": wanted.contains(k.id), "n": all.iter().filter(|v| v["tipo"] == k.id && v["visto"] == false).count() })).collect();
    Ok(json!({ "da_vedere": all.iter().filter(|v| v["visto"] == false).count(), "tipi": kinds, "items": all,
        "acceso": setting(c, ON)? == "1", "anticipo": ahead(c)?, "ora": hour(c)?.format("%H:%M").to_string() }))
}

/// What the system has to be told now: only when it is turned on, only the kinds wanted, nothing said or set aside
/// already, and from the hour chosen on unless it cannot wait. Nothing is marked here: `sent` does it, after the
/// system took them. More than `MOST` are also given as one (`insieme`), for who tells them.
pub fn due(c: &Connection, now: NaiveDateTime) -> Res<Value> {
    let w = Words::of(c)?;
    let mut out = json!({ "avvisi": [], "insieme": null, "apri": w.say("Apri") });
    if setting(c, ON)? != "1" { return Ok(out); }
    let (wanted, late) = (wanted(c)?, now.time() >= hour(c)?);
    let all: Vec<Value> = found(c, now)?.into_iter().filter(|v| v["inviato"] == false && v["visto"] == false && wanted.contains(name(&v["tipo"])) && (late || v["urgente"] == true)).collect();
    if all.len() > MOST {
        let mut titles: Vec<&str> = all.iter().take(MOST).map(|v| name(&v["titolo"])).collect();
        titles.push("…");
        out["insieme"] = json!({ "titolo": w.say("Avvisi: {n}").replace("{n}", &all.len().to_string()), "testo": titles.join(" · "), "pagina": "/avvisi" });
    }
    out["avvisi"] = json!(all);
    Ok(out)
}

fn keys(b: &Value) -> Res<Vec<&str>> {
    let l: Vec<&str> = b["chiavi"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if l.len() > 500 || l.iter().any(|k| k.len() > 80) { return Err(Error::new(422, "Dati non validi.")); }
    Ok(l)
}
fn stamp(now: NaiveDateTime) -> String { now.format("%Y-%m-%dT%H:%M:%S").to_string() }
/// What is no longer true, after a while. Never what is still in the list: a subscription that ended a year ago stays seen.
fn prune(c: &Connection, now: NaiveDateTime, current: &[Value]) -> Res<()> {
    let old = stamp(now - Duration::days(KEPT));
    let gone: Vec<String> = c.prepare("SELECT chiave FROM avvisi WHERE max(coalesce(inviato_il, ''), coalesce(visto_il, '')) < ?")?.query_map([&old], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for k in gone.iter().filter(|k| !current.iter().any(|v| v["chiave"] == **k)) { c.execute("DELETE FROM main.avvisi WHERE chiave = ?", [k])?; }
    Ok(())
}
/// The system took them. Only what is in the list is written: this table is no place for anything else.
pub fn sent(c: &Connection, now: NaiveDateTime, b: &Value) -> Res<Value> {
    let (current, at) = (found(c, now)?, stamp(now));
    for k in keys(b)?.into_iter().filter(|k| current.iter().any(|v| v["chiave"] == *k)) {
        c.execute("INSERT INTO main.avvisi (chiave, inviato_il) VALUES (?1, ?2) ON CONFLICT (chiave) DO UPDATE SET inviato_il = coalesce(inviato_il, ?2)", params![k, at])?;
    }
    prune(c, now, &current)?;
    Ok(json!({}))
}
/// The person set them aside: those named, or all of them (`tutti`), or only those of a kind (`tipo`).
pub fn seen(c: &Connection, now: NaiveDateTime, b: &Value) -> Res<Value> {
    let (current, at, named) = (found(c, now)?, stamp(now), keys(b)?);
    for v in current.iter().filter(|v| if b["tutti"] == true { b["tipo"].is_null() || v["tipo"] == b["tipo"] } else { named.contains(&name(&v["chiave"])) }) {
        c.execute("INSERT INTO main.avvisi (chiave, visto_il) VALUES (?1, ?2) ON CONFLICT (chiave) DO UPDATE SET visto_il = coalesce(visto_il, ?2)", params![v["chiave"].as_str(), at])?;
    }
    prune(c, now, &current)?;
    list(c, now)
}
/// The wishes that were ordered and are not here yet, by the day they are expected (`orders.rs`).
fn orders(d: &Day, when: &str) -> Res<Vec<Value>> {
    rows(d.c, &format!("SELECT l.id, l.titolo, l.atteso_il, trim(coalesce(l.from_where, '')) AS negozio FROM libri l WHERE l.deleted_at IS NULL AND {} AND l.atteso_il {when} ?1 ORDER BY l.atteso_il, l.id", crate::orders::OPEN), &[iso(d.today)])
}
/// The day an order is expected: said that day only, the day after it is late.
fn arriving(d: &Day) -> Res<Vec<Value>> {
    Ok(orders(d, "=")?.iter().filter_map(|x| {
        let text = if name(&x["negozio"]).is_empty() { d.w.say("È atteso oggi.") } else { d.w.say("Ordinato da {p}: è atteso oggi.").replace("{p}", name(&x["negozio"])) };
        Some(d.notice(("arrivo", x["id"].as_i64()?, d.today), &x["titolo"], text, format!("/libro/{}", x["id"]), json!({ "libro": x["id"] })))
    }).collect())
}
/// Late as a loan is: from the day after the one it was expected, and then once a week until it is here.
fn late_orders(d: &Day) -> Res<Vec<Value>> {
    Ok(orders(d, "<")?.iter().filter_map(|x| {
        let day = date(&x["atteso_il"])?;
        let text = d.w.say("Atteso il {d}: non è ancora arrivato.").replace("{d}", &d.w.day(&day.to_string()));
        Some(d.notice(("ritardo", x["id"].as_i64()?, d.again(day)), &x["titolo"], text, format!("/libro/{}", x["id"]), json!({ "libro": x["id"] })))
    }).collect())
}
