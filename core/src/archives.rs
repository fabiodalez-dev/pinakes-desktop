//! Archives: units after ISAD(G) in a tree, the people and bodies around them, what they did and where, and the
//! files of each unit. The names of the columns are those of the Archives plugin of Pinakes, so nothing is lost on the way.
use crate::{catalog::rows, search, text, App, Error, Req, Res};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection};
use serde_json::{json, Value};

/// No file of an archive is larger: a copy of the library carries them all.
pub const LARGEST: usize = 100 * 1024 * 1024;
/// The deepest tree; a longer chain is a ring.
const DEEP: usize = 200;

enum Is { Text(usize), Number(i64, i64), Real(f64), One(&'static [&'static str]), Yes, Same, Other(&'static str), Link }
use Is::*;

pub struct Kind { pub(crate) table: &'static str, name: &'static str, short: &'static str, fields: &'static [(&'static str, Is)], index: &'static str }

const ACCRUALS: &[&str] = &["none", "completed", "ongoing", "irregular"];
const MATERIAL: &[&str] = &["text", "photograph", "poster", "postcard", "drawing", "audio", "video", "other", "map", "picture", "object", "film", "microform", "electronic", "mixed"];
const ROLES: [&str; 5] = ["creator", "subject", "recipient", "custodian", "associated"];
const LONG: usize = 100_000;

const UNITS: Kind = Kind { table: "archivio_unita", name: "constructed_title", short: "unita", fields: &[
    ("parent_id", Same), ("reference_code", Text(64)), ("institution_code", Text(64)), ("level", One(&["fonds", "series", "file", "item"])),
    ("constructed_title", Text(500)), ("formal_title", Text(500)), ("date_start", Number(-32768, 32767)), ("date_end", Number(-32768, 32767)), ("predominant_dates", Text(255)), ("date_gaps", Text(255)),
    ("extent", Text(500)), ("scope_content", Text(LONG)), ("appraisal", Text(LONG)), ("accruals", One(ACCRUALS)), ("arrangement_system", Text(LONG)), ("access_conditions", Text(LONG)), ("reproduction_rules", Text(LONG)),
    ("language_codes", Text(255)), ("finding_aids", Text(LONG)), ("originals_location", Text(500)), ("copies_location", Text(500)), ("related_units", Text(LONG)), ("archival_history", Text(LONG)), ("acquisition_source", Text(LONG)),
    ("physical_location", Text(255)), ("material_status", One(&["unclassified", "cataloguing", "completed"])), ("registration_date", Text(10)), ("specific_material", One(MATERIAL)), ("dimensions", Text(255)), ("color_mode", One(&["bw", "color", "mixed"])),
    ("photographer", Text(255)), ("publisher", Text(255)), ("collection_name", Text(255)), ("local_classification", Text(64)), ("iiif_manifest_url", Link), ("rights_statement_url", Link), ("ark_identifier", Text(255)), ("version_note", Text(500)), ("published", Yes),
], index: "reference_code, constructed_title, formal_title, scope_content, archival_history, related_units, extent, photographer, publisher, collection_name, local_classification, ark_identifier, physical_location, date_start, date_end, predominant_dates" };
const AGENTS: Kind = Kind { table: "archivio_soggetti", name: "authorised_form", short: "soggetti", fields: &[
    ("type", One(&["person", "corporate", "family"])), ("authorised_form", Text(500)), ("parallel_forms", Text(LONG)), ("other_forms", Text(LONG)), ("identifiers", Text(500)), ("dates_of_existence", Text(255)), ("birth_date", Text(10)), ("death_date", Text(10)),
    ("place_of_origin", Text(255)), ("history", Text(LONG)), ("places", Text(LONG)), ("legal_status", Text(255)), ("functions", Text(LONG)), ("mandates", Text(LONG)), ("internal_structure", Text(LONG)), ("general_context", Text(LONG)),
    ("gender", One(&["female", "male", "other", "unknown"])), ("external_refs", Text(LONG)), ("autore_id", Other("autori")),
], index: "authorised_form, parallel_forms, other_forms, identifiers, dates_of_existence, place_of_origin, places, functions, history" };
const ACTIVITIES: Kind = Kind { table: "archivio_attivita", name: "title", short: "attivita", fields: &[
    ("title", Text(500)), ("description", Text(LONG)), ("activity_type", One(&["function", "activity", "transaction", "task", "mandate"])), ("parent_id", Same), ("date_start", Text(10)), ("date_end", Text(10)), ("is_ongoing", Yes), ("agent_id", Other("archivio_soggetti")), ("source_ref", Text(500)),
], index: "title, description, source_ref" };
const PLACES: Kind = Kind { table: "archivio_luoghi", name: "name", short: "luoghi", fields: &[
    ("name", Text(500)), ("place_type", One(&["country", "region", "province", "municipality", "locality", "building", "room", "geographic_feature", "other"])), ("parent_id", Same), ("latitude", Real(90.0)), ("longitude", Real(180.0)),
    ("geonames_id", Text(32)), ("wikidata_id", Text(32)), ("tgn_id", Text(32)), ("description", Text(LONG)), ("date_start", Text(10)), ("date_end", Text(10)),
], index: "name, description" };

fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }
fn int(i: i64) -> Sql { Sql::Integer(i) }

/// The four tables by the name they have in an address.
pub fn kind(s: &str) -> Res<&'static Kind> {
    Ok(match s { "units" => &UNITS, "agents" => &AGENTS, "activities" => &ACTIVITIES, "places" => &PLACES, _ => return Err(gone()) })
}
pub(crate) fn by_short(s: &str) -> Res<&'static Kind> { [&UNITS, &AGENTS, &ACTIVITIES, &PLACES].into_iter().find(|k| k.short == s).ok_or_else(|| bad("Valore non valido.", "tipo")) }

fn row(c: &Connection, k: &Kind, id: i64) -> Res<Value> {
    let mut v = rows(c, &format!("SELECT * FROM {} WHERE id = ?", k.table), &[int(id)])?.pop().ok_or_else(gone)?;
    for x in ["cerca", "cerca_fold"] { v.as_object_mut().unwrap().remove(x); }
    Ok(v)
}

/// From the top down to the one above `id`.
fn above(c: &Connection, k: &Kind, id: i64) -> Res<Vec<Value>> {
    if !k.fields.iter().any(|f| f.0 == "parent_id") { return Ok(vec![]); }
    rows(c, &format!("WITH RECURSIVE t(id, up, n) AS (SELECT id, parent_id, 0 FROM {0} WHERE id = ?1 UNION ALL SELECT g.id, g.parent_id, n + 1 FROM {0} g JOIN t ON g.id = t.up WHERE n < {DEEP}) \
        SELECT g.id, g.{1} AS nome FROM t JOIN {0} g ON g.id = t.id WHERE n > 0 ORDER BY n DESC", k.table, k.name), &[int(id)])
}

/// What a list shows of a unit: how many stand under it, how many files it has, and the picture it is known by.
const UNIT: &str = "SELECT u.id, u.parent_id, u.reference_code, u.institution_code, u.level, u.constructed_title, u.formal_title, u.date_start, u.date_end, u.extent, u.specific_material, u.material_status, u.published, \
    (SELECT count(*) FROM archivio_unita x WHERE x.parent_id = u.id) AS dentro, (SELECT count(*) FROM archivio_file f WHERE f.unita_id = u.id) AS allegati, \
    (SELECT file FROM archivio_file f WHERE f.unita_id = u.id AND f.mime IN ('image/jpeg', 'image/png', 'image/gif', 'image/webp') ORDER BY ordine, id LIMIT 1) AS immagine FROM archivio_unita u";
/// Seen by everybody only when nothing above it is kept back.
const SEEN: &str = "NOT EXISTS (WITH RECURSIVE t(id, up, p, n) AS (SELECT id, parent_id, published, 0 FROM archivio_unita WHERE id = u.id UNION ALL SELECT g.id, g.parent_id, g.published, n + 1 FROM archivio_unita g JOIN t ON g.id = t.up WHERE n < 200) SELECT 1 FROM t WHERE p = 0)";

/// The persons everybody may see: not those who are only in papers kept back.
fn met(id: &str) -> String {
    format!("({id} NOT IN (SELECT soggetto_id FROM archivio_ruoli) OR {id} IN (SELECT r.soggetto_id FROM archivio_ruoli r JOIN archivio_unita u ON u.id = r.unita_id WHERE {SEEN}))")
}
/// `UNIT`, without counting what is kept back.
fn unit_sql(public: bool) -> String {
    if public { UNIT.replace("x.parent_id = u.id)", "x.parent_id = u.id AND x.published <> 0)") } else { UNIT.into() }
}

pub fn list(c: &Connection, k: &Kind, r: &Req) -> Res<Value> {
    let public = r.q("pubblici") == "1";
    let (mut w, mut p): (Vec<String>, Vec<Sql>) = (vec!["1".into()], vec![]);
    let units = k.short == "unita";
    let terms = search::terms(r.q("q"));
    for t in terms.iter().take(search::MAX_TERMS) {
        if t.exact { w.push("instr(u.cerca, ?) > 0".into()); p.push(Sql::Text(t.term.to_lowercase())); }
        else { w.push("instr(u.cerca_fold, ?) > 0".into()); p.push(Sql::Text(text::fold(&t.term))); }
    }
    let mut narrow = !terms.is_empty();
    for (q, col) in if units { &[("livello", "level"), ("materiale", "specific_material"), ("stato", "material_status")][..] } else { &[("tipo", "type"), ("tipo", "activity_type"), ("tipo", "place_type")][..] } {
        if r.q(q).is_empty() || !k.fields.iter().any(|f| f.0 == *col) { continue; }
        w.push(format!("u.{col} = ?"));
        p.push(Sql::Text(r.q(q).into()));
        narrow = true;
    }
    if units && !r.q("soggetto").is_empty() { w.push("u.id IN (SELECT unita_id FROM archivio_ruoli WHERE soggetto_id = ?)".into()); p.push(int(r.q("soggetto").parse().unwrap_or(0))); narrow = true; }
    if units && public { w.push(SEEN.into()); }
    if k.short == "soggetti" && public { w.push(met("u.id")); }
    // the tree is opened a level at a time; what is looked for may be at any level
    if units && !narrow && r.q("tutti") != "1" {
        match r.q("dentro").parse::<i64>() { Ok(i) => { w.push("u.parent_id = ?".into()); p.push(int(i)); } _ => w.push("u.parent_id IS NULL".into()) }
    }
    let w = w.join(" AND ");
    let sql = match k.short {
        "unita" => format!("{} WHERE {w} ORDER BY {}u.ordine, u.reference_code, u.id", unit_sql(public), if narrow { "u.date_start IS NULL, u.date_start, " } else { "" }),
        "soggetti" => format!("SELECT u.id, u.authorised_form AS nome, u.type AS tipo, u.dates_of_existence, u.autore_id, (SELECT count(DISTINCT unita_id) FROM archivio_ruoli x WHERE x.soggetto_id = u.id{}) AS unita FROM archivio_soggetti u WHERE {w} ORDER BY in_ordine(u.authorised_form), u.id", if public { format!(" AND x.unita_id IN (SELECT u.id FROM archivio_unita u WHERE {SEEN})") } else { String::new() }),
        "attivita" => format!("SELECT u.id, u.title AS nome, u.activity_type AS tipo, u.parent_id, u.date_start, u.date_end, u.is_ongoing FROM archivio_attivita u WHERE {w} ORDER BY in_ordine(u.title), u.id"),
        _ => format!("SELECT u.id, u.name AS nome, u.place_type AS tipo, u.parent_id FROM archivio_luoghi u WHERE {w} ORDER BY in_ordine(u.name), u.id"),
    };
    let mut v = rows(c, &sql, &p)?;
    if terms.iter().any(|t| t.exact) {
        // the exact spelling begins a word, as in the search of the books
        let said: std::collections::HashMap<i64, (String, String)> = c.prepare(&format!("SELECT id, cerca, cerca_fold FROM {}", k.table))?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?;
        v.retain(|x| said.get(&x["id"].as_i64().unwrap_or(0)).is_some_and(|(a, b)| search::matches(a, b, &terms)));
    }
    let total = v.len();
    let most = r.q("per").parse().unwrap_or(500usize).clamp(1, 5000);
    v.truncate(most);
    if units && narrow { for x in &mut v { x["sopra"] = json!(above(c, k, x["id"].as_i64().unwrap_or(0))?); } }
    Ok(json!({ "items": v, "total": total }))
}

/// Everything about one, with what stands around it. `public`: only what everybody may see.
pub fn get(c: &Connection, k: &Kind, id: i64, public: bool) -> Res<Value> {
    let mut v = row(c, k, id)?;
    let and = if public { format!(" AND {SEEN}") } else { String::new() };
    let me = [int(id)];
    if k.short == "unita" {
        if public && rows(c, &format!("SELECT u.id FROM archivio_unita u WHERE u.id = ? {and}"), &me)?.is_empty() { return Err(gone()); }
        v["figli"] = json!(rows(c, &format!("{} WHERE u.parent_id = ? {and} ORDER BY u.ordine, u.reference_code, u.id", unit_sql(public)), &me)?);
        v["file"] = json!(rows(c, "SELECT id, unita_id, file, nome, mime FROM archivio_file WHERE unita_id = ? ORDER BY ordine, id", &me)?);
        v["soggetti"] = json!(rows(c, "SELECT s.id, s.authorised_form AS nome, s.type AS tipo, s.dates_of_existence, r.role FROM archivio_ruoli r JOIN archivio_soggetti s ON s.id = r.soggetto_id WHERE r.unita_id = ? ORDER BY r.role, in_ordine(s.authorised_form)", &me)?);
    }
    if k.short == "soggetti" {
        if public && rows(c, &format!("SELECT s.id FROM archivio_soggetti s WHERE s.id = ? AND {}", met("s.id")), &me)?.is_empty() { return Err(gone()); }
        v["unita"] = json!(rows(c, &format!("SELECT u.*, r.role FROM ({}) u JOIN archivio_ruoli r ON r.unita_id = u.id WHERE r.soggetto_id = ? {and} ORDER BY u.date_start IS NULL, u.date_start, u.reference_code", unit_sql(public)), &me)?);
        v["autore"] = json!(rows(c, "SELECT id, nome, (SELECT count(DISTINCT j.libro_id) FROM libri_autori j JOIN libri l ON l.id = j.libro_id WHERE j.autore_id = a.id AND l.deleted_at IS NULL) AS libri FROM autori a WHERE id = ?", &[v["autore_id"].as_i64().map_or(Sql::Null, int)])?.pop());
    }
    if k.short == "attivita" { v["agente"] = json!(rows(c, &format!("SELECT id, authorised_form AS nome FROM archivio_soggetti s WHERE id = ?{}", if public { format!(" AND {}", met("s.id")) } else { String::new() }), &[v["agent_id"].as_i64().map_or(Sql::Null, int)])?.pop()); }
    if ["attivita", "luoghi"].contains(&k.short) { v["figli"] = json!(rows(c, &format!("SELECT id, {} AS nome FROM {} WHERE parent_id = ? ORDER BY in_ordine(nome)", k.name, k.table), &me)?); }
    v["sopra"] = json!(above(c, k, id)?);
    let mut near = rows(c, "SELECT id, da_tipo AS tipo, da_id AS altro, ric_predicate, qualifier, certainty, date_start, date_end, source_ref, 1 AS arriva FROM archivio_relazioni WHERE a_tipo = ?1 AND a_id = ?2 \
        UNION ALL SELECT id, a_tipo, a_id, ric_predicate, qualifier, certainty, date_start, date_end, source_ref, 0 FROM archivio_relazioni WHERE da_tipo = ?1 AND da_id = ?2 ORDER BY 2, 1", &[Sql::Text(k.short.into()), int(id)])?;
    let mut kept = vec![];
    for mut x in near.drain(..) {
        let o = by_short(x["tipo"].as_str().unwrap_or(""))?;
        let who = if o.short == "unita" { rows(c, &format!("SELECT u.constructed_title AS nome FROM archivio_unita u WHERE u.id = ? {and}"), &[int(x["altro"].as_i64().unwrap_or(0))])? } else { rows(c, &format!("SELECT {} AS nome FROM {} g WHERE id = ?{}", o.name, o.table, if public && o.short == "soggetti" { format!(" AND {}", met("g.id")) } else { String::new() }), &[int(x["altro"].as_i64().unwrap_or(0))])? };
        let Some(w) = who.into_iter().next() else { continue };
        x["nome"] = w["nome"].clone();
        kept.push(x);
    }
    v["relazioni"] = json!(kept);
    Ok(v)
}

/// What a field may hold, in the form the table keeps it.
fn value(c: &Connection, k: &Kind, id: Option<i64>, name: &str, is: &Is, v: &Value) -> Res<Sql> {
    let s = match v { Value::String(s) => text::trim(s).to_string(), Value::Number(n) => n.to_string(), Value::Bool(b) => i32::from(*b).to_string(), _ => String::new() };
    let no = || bad("Valore non valido.", name);
    if let Yes = is { return Ok(int(i64::from(s == "1"))); }
    if s.is_empty() { return Ok(Sql::Null); }
    Ok(match is {
        Text(most) => {
            if s.chars().count() > *most { return Err(bad("Il testo è troppo lungo.", name)); }
            // an address of the resolver around the identifier is left out
            Sql::Text(if name == "ark_identifier" { re!(r"(?i)\Ahttps?://[^/]+/(ark:/.+)\z").captures(&s).map_or(s.clone(), |m| m[1].to_string()) } else { s })
        }
        Number(a, b) => int(s.parse::<i64>().ok().filter(|n| (*a..=*b).contains(n)).ok_or_else(no)?),
        Real(most) => Sql::Real(s.replace(',', ".").parse::<f64>().ok().filter(|n| n.abs() <= *most).ok_or_else(no)?),
        One(l) => Sql::Text(l.contains(&s.as_str()).then_some(s).ok_or_else(no)?),
        Link => Sql::Text(Some(s).filter(|s| s.len() <= 2000 && url::Url::parse(s).is_ok_and(|u| ["http", "https"].contains(&u.scheme()))).ok_or_else(|| bad("Scrivi un indirizzo completo, che inizi con https://.", name))?),
        Other(t) => { let n: i64 = s.parse().map_err(|_| no())?; if rows(c, &format!("SELECT id FROM {t} WHERE id = ?"), &[int(n)])?.is_empty() { return Err(no()); } int(n) }
        Same => {
            let n: i64 = s.parse().map_err(|_| no())?;
            row(c, k, n).map_err(|_| no())?;
            if id.is_some_and(|i| i == n) || above(c, k, n)?.iter().any(|x| Some(x["id"].as_i64().unwrap_or(0)) == id) { return Err(bad("Non può stare dentro sé stesso.", name)); }
            int(n)
        }
        Yes => unreachable!(),
    })
}

/// Lays the words the search reads.
pub(crate) fn index(c: &Connection, k: &Kind, id: i64) -> Res<()> {
    let all = c.query_row(&format!("SELECT {} FROM {} WHERE id = ?", k.index, k.table), [id], |r| {
        (0..r.as_ref().column_count()).map(|i| Ok(match r.get::<_, Sql>(i)? { Sql::Text(s) => s, Sql::Integer(n) => n.to_string(), _ => String::new() })).collect::<Result<Vec<_>, _>>()
    })?.join("\u{1f}");
    c.execute(&format!("UPDATE {} SET cerca = ?, cerca_fold = ? WHERE id = ?", k.table), params![all.to_lowercase(), text::fold(&all), id])?;
    Ok(())
}

/// Makes one, or changes the fields that are named.
pub fn save(c: &Connection, k: &Kind, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| row(c, k, i)).transpose()?;
    let (mut cols, mut vals) = (vec![], vec![]);
    for (name, is) in k.fields {
        let Some(v) = b.get(*name) else { continue };
        let v = value(c, k, id, name, is, v)?;
        // what must be there goes back to what it is when nothing is said
        if v == Sql::Null && ["institution_code", "material_status", "specific_material", "activity_type", "place_type"].contains(name) && old.is_none() { continue; }
        let v = match (*name, v) { ("institution_code", Sql::Null) => Sql::Text("PINAKES".into()), ("material_status", Sql::Null) => Sql::Text("unclassified".into()), ("specific_material", Sql::Null) => Sql::Text("text".into()), (_, v) => v };
        cols.push(*name);
        vals.push(v);
    }
    let said = |f: &str| cols.iter().position(|x| *x == f).map(|i| vals[i].clone());
    let now = |f: &str| said(f).unwrap_or_else(|| old.as_ref().map_or(Sql::Null, |o| match &o[f] { Value::String(s) => Sql::Text(s.clone()), Value::Number(n) => n.as_i64().map_or(Sql::Null, int), _ => Sql::Null }));
    if now(k.name) == Sql::Null { return Err(bad("Il nome è obbligatorio.", k.name)); }
    for f in ["type", "level", "activity_type", "place_type"] {
        if k.fields.iter().any(|x| x.0 == f) && now(f) == Sql::Null && !(old.is_none() && ["activity_type", "place_type"].contains(&f)) { return Err(bad("Valore non valido.", f)); }
    }
    if k.short == "unita" {
        if now("reference_code") == Sql::Null { return Err(bad("Il codice di riferimento è obbligatorio.", "reference_code")); }
        if let (Sql::Integer(a), Sql::Integer(z)) = (now("date_start"), now("date_end")) { if z < a { return Err(bad("L’anno di fine non può precedere quello di inizio.", "date_end")); } }
        let inst = match now("institution_code") { Sql::Null => Sql::Text("PINAKES".into()), v => v };
        if !rows(c, "SELECT id FROM archivio_unita WHERE reference_code = ? AND institution_code = ? AND id <> ?", &[now("reference_code"), inst, int(id.unwrap_or(0))])?.is_empty() { return Err(Error::new(409, "Questo codice di riferimento c’è già.").with(json!({ "field": "reference_code" }))); }
        if let Sql::Text(a) = now("ark_identifier") {
            if !a.to_lowercase().starts_with("ark:/") { return Err(bad("Un identificatore ARK inizia con ark:/.", "ark_identifier")); }
            if !rows(c, "SELECT id FROM archivio_unita WHERE ark_identifier = ? AND id <> ?", &[Sql::Text(a), int(id.unwrap_or(0))])?.is_empty() { return Err(Error::new(409, "Questo identificatore ARK è già di un’altra unità.").with(json!({ "field": "ark_identifier" }))); }
        }
    }
    let id = match id {
        Some(i) => {
            if !cols.is_empty() {
                vals.push(int(i));
                c.execute(&format!("UPDATE {} SET {}{} WHERE id = ?", k.table, cols.iter().map(|x| format!("{x} = ?")).collect::<Vec<_>>().join(", "), if k.short == "unita" { ", updated_at = datetime('now')" } else { "" }), params_from_iter(&vals))?;
            }
            i
        }
        None => {
            c.execute(&format!("INSERT INTO {} ({}) VALUES ({})", k.table, cols.join(", "), vec!["?"; cols.len()].join(", ")), params_from_iter(&vals))?;
            let i = c.last_insert_rowid();
            if k.short == "unita" { c.execute("UPDATE archivio_unita SET ordine = (SELECT coalesce(max(x.ordine), 0) + 1 FROM archivio_unita x WHERE x.parent_id IS archivio_unita.parent_id AND x.id <> ?1) WHERE id = ?1", [i])?; }
            i
        }
    };
    if k.short == "unita" {
        if let Some(l) = b["soggetti"].as_array() {
            c.execute("DELETE FROM archivio_ruoli WHERE unita_id = ?", [id])?;
            for x in l { role(c, id, x)?; }
        }
    }
    index(c, k, id)?;
    Ok(id)
}

/// Ties a unit to a person or a body, who is made if only the name is known.
fn role(c: &Connection, unit: i64, x: &Value) -> Res<()> {
    let role = x["role"].as_str().filter(|r| ROLES.contains(r)).ok_or_else(|| bad("Valore non valido.", "role"))?;
    let who = match x["id"].as_i64() {
        Some(i) => { row(c, &AGENTS, i)?; i }
        None => {
            let name = text::trim(x["nome"].as_str().unwrap_or(""));
            if name.is_empty() { return Ok(()); }
            let kind = x["type"].as_str().unwrap_or("person");
            match rows(c, "SELECT id, authorised_form AS n FROM archivio_soggetti ORDER BY id", &[])?.into_iter().find(|r| r["n"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase()) {
                Some(r) => r["id"].as_i64().unwrap_or(0),
                None => save(c, &AGENTS, None, &json!({ "type": kind, "authorised_form": name }))?,
            }
        }
    };
    c.execute("INSERT OR IGNORE INTO archivio_ruoli (unita_id, soggetto_id, role) VALUES (?,?,?)", params![unit, who, role])?;
    Ok(())
}

/// Takes one away, a unit with all that stands under it. Gives the files nobody names any more.
pub fn delete(c: &Connection, k: &Kind, id: i64) -> Res<Vec<Value>> {
    row(c, k, id)?;
    let under = "WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM archivio_unita g JOIN t ON g.parent_id = t.id) ";
    let files = if k.short == "unita" { rows(c, &format!("{under} SELECT file FROM archivio_file WHERE unita_id IN (SELECT id FROM t)"), &[int(id)])? } else { vec![] };
    c.execute(&format!("DELETE FROM {} WHERE id = ?", k.table), [id])?;
    // a relation has its two ends in different tables: the ones left with one end go by hand
    for x in [&UNITS, &AGENTS, &ACTIVITIES, &PLACES] {
        for e in ["da", "a"] { c.execute(&format!("DELETE FROM archivio_relazioni WHERE {e}_tipo = ?1 AND {e}_id NOT IN (SELECT id FROM {0})", x.table), [x.short])?; }
    }
    Ok(files.into_iter().map(|f| f["file"].clone()).collect())
}

/// How many units go with this one, itself left out.
pub fn under(c: &Connection, id: i64) -> Res<i64> {
    Ok(c.query_row("WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM archivio_unita g JOIN t ON g.parent_id = t.id) SELECT count(*) - 1 FROM t", [id], |r| r.get(0))?)
}

pub fn order(c: &Connection, table: &str, ids: &[i64]) -> Res<()> {
    for (n, i) in ids.iter().enumerate() { c.execute(&format!("UPDATE {table} SET ordine = ? WHERE id = ?"), params![n as i64 + 1, i])?; }
    Ok(())
}

pub fn relate(c: &Connection, b: &Value) -> Res<i64> {
    let end = |e: &str| -> Res<(&'static str, i64)> {
        let k = by_short(b[format!("{e}_tipo")].as_str().unwrap_or(""))?;
        let i = b[format!("{e}_id")].as_i64().ok_or_else(|| bad("Scegli con che cosa.", "altro"))?;
        row(c, k, i)?;
        Ok((k.short, i))
    };
    let (a, z) = (end("da")?, end("a")?);
    if a == z { return Err(bad("Non può essere in relazione con sé stesso.", "altro")); }
    let s = |f: &str| b[f].as_str().map(text::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(500).collect::<String>());
    let p = s("ric_predicate").filter(|p| re!(r"\A[A-Za-z][A-Za-z0-9_:-]{1,99}\z").is_match(p)).ok_or_else(|| bad("Valore non valido.", "ric_predicate"))?;
    let sure = s("certainty").unwrap_or_else(|| "certain".into());
    if !["certain", "probable", "uncertain"].contains(&sure.as_str()) { return Err(bad("Valore non valido.", "certainty")); }
    if c.execute("INSERT OR IGNORE INTO archivio_relazioni (da_tipo, da_id, a_tipo, a_id, ric_predicate, qualifier, certainty, date_start, date_end, source_ref) VALUES (?,?,?,?,?,?,?,?,?,?)",
        params![a.0, a.1, z.0, z.1, p, s("qualifier"), sure, s("date_start"), s("date_end"), s("source_ref")])? == 0 { return Err(Error::new(409, "Questa relazione c’è già.")); }
    Ok(c.last_insert_rowid())
}
pub fn unrelate(c: &Connection, id: i64) -> Res<()> { if c.execute("DELETE FROM archivio_relazioni WHERE id = ?", [id])? == 0 { Err(gone()) } else { Ok(()) } }

// ---- files -------------------------------------------------------------------

/// What a file is, by what it holds and never by its name.
pub fn file_kind(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if let Some(k) = crate::scrape::image_kind(b) { return Some(k); }
    let at = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    Some(match b {
        _ if at(0, b"%PDF-") => ("pdf", "application/pdf"),
        _ if at(0, b"II*\0") || at(0, b"MM\0*") => ("tif", "image/tiff"),
        _ if at(4, b"ftyp") => if at(8, b"M4A") { ("m4a", "audio/mp4") } else { ("mp4", "video/mp4") },
        _ if at(0, b"RIFF") && at(8, b"WAVE") => ("wav", "audio/wav"),
        _ if at(0, b"OggS") => ("ogg", "audio/ogg"),
        _ if at(0, b"fLaC") => ("flac", "audio/flac"),
        _ if at(0, b"\x1aE\xdf\xa3") => ("webm", "video/webm"),
        _ if at(0, b"ID3") || (b.len() > 2 && b[0] == 0xff && b[1] & 0xe0 == 0xe0) => ("mp3", "audio/mpeg"),
        _ => return None,
    })
}

/// Whether a file of this name is one of an archive, which may be larger than a cover and is not always a picture.
pub fn is_file(name: &str) -> bool { re!(r"\Aa\d{1,19}-\d{1,20}\.(?:jpg|png|gif|webp|pdf|tif|mp4|m4a|wav|ogg|flac|webm|mp3)\z").is_match(name) }

/// Writes a file in the folder of the library, under a name of its own: `whose` it is and when.
pub(crate) fn keep(app: &App, whose: &str, ext: &str, bytes: &[u8]) -> Res<String> {
    let file = format!("{whose}-{}.{ext}", chrono::Utc::now().timestamp_micros());
    let to = app.dir.join("copertine").join(&file);
    // two files in the same instant must not become one
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?;
    // a disk that is full leaves no half of a file behind
    if let Err(e) = std::io::Write::write_all(&mut f, bytes) { let _ = std::fs::remove_file(&to); return Err(e.into()); }
    Ok(file)
}
/// The name a file came with, without the folders it was in.
pub(crate) fn said(name: &str) -> String { text::collapse(name.rsplit(['/', '\\']).next().unwrap_or("")).chars().filter(|c| !c.is_control()).take(200).collect() }
/// The same name as every system takes it; `or` when nothing is left of it.
pub(crate) fn safe_title(name: &str, or: &str) -> String {
    let mut name: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    // Windows forgets the dots and the spaces at the end
    name.truncate(name.trim_end_matches(['.', ' ']).len());
    if name.trim_matches(['.', ' ', '_']).is_empty() { or.into() } else { name }
}

pub fn attach(app: &App, unit: i64, name: &str, bytes: &[u8]) -> Res<Value> {
    if bytes.len() > LARGEST { return Err(Error::new(413, "Il file supera i 100 MB.")); }
    let (ext, mime) = file_kind(bytes).ok_or_else(|| Error::new(422, "Formato non supportato. Sono ammessi immagini, PDF, audio e video."))?;
    row(&app.db(), &UNITS, unit)?;
    let file = keep(app, &format!("a{unit}"), ext, bytes)?;
    let c = app.db();
    let said = said(name);
    if let Err(e) = c.execute("INSERT INTO archivio_file (unita_id, file, nome, mime, ordine) VALUES (?1, ?2, ?3, ?4, (SELECT coalesce(max(ordine), 0) + 1 FROM archivio_file WHERE unita_id = ?1))", params![unit, file, said, mime]) {
        let _ = std::fs::remove_file(app.dir.join("copertine").join(&file));
        return Err(e.into());
    }
    Ok(json!({ "id": c.last_insert_rowid(), "unita_id": unit, "file": file, "nome": said, "mime": mime }))
}
pub fn file(c: &Connection, id: i64) -> Res<Value> { rows(c, "SELECT * FROM archivio_file WHERE id = ?", &[int(id)])?.pop().ok_or_else(gone) }
pub fn rename(c: &Connection, id: i64, name: &str) -> Res<()> {
    file(c, id)?;
    c.execute("UPDATE archivio_file SET nome = ? WHERE id = ?", params![text::collapse(name).chars().take(200).collect::<String>(), id])?;
    Ok(())
}
/// The file with the name it came with, for whoever saves it.
pub fn read(app: &App, id: i64) -> Res<(String, String, Vec<u8>)> {
    let f = file(&app.db(), id)?;
    let own = f["file"].as_str().filter(|n| is_file(n)).ok_or_else(gone)?;
    let bytes = std::fs::read(app.dir.join("copertine").join(own)).map_err(|_| gone())?;
    let ext = own.rsplit('.').next().unwrap_or("");
    let mut name = safe_title(f["nome"].as_str().unwrap_or(""), own);
    // The system opens a file by the end of its name, so that is told by what it holds and never by who gave it:
    // «Lettera.bat» with a PDF inside is «Lettera.bat.pdf». The row, too, may come from a copy made by somebody else.
    let (ext, mime) = file_kind(&bytes).unwrap_or((ext, "application/octet-stream"));
    let ends: &[&str] = match ext { "jpg" => &["jpg", "jpeg"], "tif" => &["tif", "tiff"], "mp4" => &["mp4", "m4v", "mov"], "ogg" => &["ogg", "oga", "ogv", "opus"], "webm" => &["webm", "mkv"], e => &[e][..] };
    if !name.rsplit_once('.').is_some_and(|(_, e)| ends.contains(&e.to_lowercase().as_str())) { name = format!("{name}.{ext}"); }
    Ok((name, mime.into(), bytes))
}

/// How many units everybody may see.
pub fn count(c: &Connection) -> Res<i64> {
    Ok(c.query_row(&format!("SELECT count(*) FROM archivio_unita u WHERE {SEEN}"), [], |r| r.get(0))?)
}
