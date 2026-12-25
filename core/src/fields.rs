//! Fields made at home: a text, a number, a date, yes or no, one of a few choices; for every item or for those of one kind.
use crate::{catalog::{self, rows}, exchange, text, types, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

const KINDS: [&str; 5] = ["testo", "numero", "data", "si_no", "scelta"];
/// What `filter` and the order of a list call the field with this number.
const NAME: &str = "campo_";

fn missing() -> Error { Error::new(404, "Elemento non trovato.") }

pub fn list(c: &Connection) -> Res<Vec<Value>> {
    let mut v = rows(c, "SELECT id, nome, tipo, scelte, tipo_media, (SELECT count(*) FROM campi_valori v JOIN libri l ON l.id = v.libro_id WHERE v.campo_id = f.id AND l.deleted_at IS NULL) AS n FROM campi f ORDER BY ordine, id", &[])?;
    for x in &mut v { x["scelte"] = x["scelte"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(json!([])); }
    Ok(v)
}

pub fn save(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let bad = |m: &str, f: &str| Error::new(422, m).with(json!({ "field": f }));
    let all = list(c)?;
    let old = id.map(|i| all.iter().find(|f| f["id"] == i).ok_or_else(missing)).transpose()?;
    let get = |k: &str| b.get(k).or(old.map(|o| &o[k])).cloned().unwrap_or(Value::Null);
    let name = text::collapse(get("nome").as_str().unwrap_or(""));
    if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
    if name.chars().count() > 60 { return Err(bad("Il nome può avere al massimo 60 caratteri.", "nome")); }
    // a column of a spreadsheet with this name must mean this field and nothing else
    if exchange::known(&name) { return Err(Error::new(409, "L’applicazione ha già un campo con questo nome.").with(json!({ "field": "nome" }))); }
    if all.iter().any(|f| Some(f) != old && f["nome"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase()) {
        return Err(Error::new(409, "Esiste già un elemento con questo nome.").with(json!({ "field": "nome" })));
    }
    if id.is_none() && all.len() >= 100 { return Err(Error::new(409, "Ci sono già troppi campi.")); }
    let kind = get("tipo");
    if !kind.as_str().is_some_and(|k| KINDS.contains(&k)) { return Err(bad("Valore non valido.", "tipo")); }
    if let Some(o) = old.filter(|o| o["tipo"] != kind) {
        // those in the bin come back with their values
        if c.query_row("SELECT EXISTS (SELECT 1 FROM campi_valori WHERE campo_id = ?)", [o["id"].as_i64()], |r| r.get(0))? {
            return Err(Error::new(409, "Questo campo ha già dei valori: il suo tipo non si cambia più.").with(json!({ "field": "tipo" })));
        }
    }
    let mut choices: Vec<String> = vec![];
    for s in get("scelte").as_array().into_iter().flatten().filter_map(Value::as_str).map(text::collapse).filter(|s| !s.is_empty()) {
        if s.chars().count() > 200 { return Err(bad("Una scelta può avere al massimo 200 caratteri.", "scelte")); }
        if !choices.iter().any(|x| x.to_lowercase() == s.to_lowercase()) { choices.push(s); }
    }
    if kind != "scelta" { choices.clear(); } else if choices.is_empty() { return Err(bad("Scrivi almeno una scelta.", "scelte")); }
    if choices.len() > 200 { return Err(bad("Le scelte possono essere al massimo 200.", "scelte")); }
    let only = match get("tipo_media").as_str() {
        None | Some("") => None,
        Some(k) => Some(types::list(c)?.iter().find(|t| t["codice"] == k).and_then(|t| t["codice"].as_str().map(String::from)).ok_or_else(|| bad("Valore non valido.", "tipo_media"))?),
    };
    let choices = json!(choices).to_string();
    Ok(match id {
        Some(i) => { c.execute("UPDATE campi SET nome = ?, tipo = ?, scelte = ?, tipo_media = ? WHERE id = ?", params![name, kind.as_str(), choices, only, i])?; i }
        None => { c.execute("INSERT INTO campi (nome, tipo, scelte, tipo_media, ordine) VALUES (?, ?, ?, ?, (SELECT coalesce(max(ordine), 0) + 1 FROM campi))", params![name, kind.as_str(), choices, only])?; c.last_insert_rowid() }
    })
}
pub fn delete(c: &Connection, id: i64) -> Res<()> {
    if c.execute("DELETE FROM campi WHERE id = ?", [id])? == 0 { Err(missing()) } else { Ok(()) }
}
pub fn order(c: &Connection, ids: &[i64]) -> Res<()> {
    for (n, i) in ids.iter().enumerate() { c.execute("UPDATE campi SET ordine = ? WHERE id = ?", params![n as i64 + 1, i])?; }
    Ok(())
}

/// A value as the field keeps it, or None when there is nothing in it.
fn value(f: &Value, v: &Value) -> Res<Option<Sql>> {
    let s = match v { Value::String(s) => text::trim(s).to_string(), Value::Number(n) => n.to_string(), Value::Bool(b) => (*b as i64).to_string(), _ => String::new() };
    if s.is_empty() { return Ok(None); }
    let bad = |m: &str| Error::new(422, m).with(json!({ "field": format!("{NAME}{}", f["id"]) }));
    Ok(Some(match f["tipo"].as_str().unwrap_or("") {
        "numero" => {
            let n = catalog::decimal(&s).filter(|_| s.chars().all(|c| c.is_ascii_digit() || ",.- ".contains(c))).ok_or_else(|| bad("Deve essere un numero."))?;
            if n.fract() == 0.0 && n.abs() < 1e15 { Sql::Integer(n as i64) } else { Sql::Real(n) }
        }
        "data" => Sql::Text(exchange::date(&s).ok_or_else(|| bad("Data non valida."))?),
        "si_no" => Sql::Integer(match s.to_lowercase().as_str() { "0" | "no" | "false" | "non" | "nein" | "nej" => 0, x if exchange::yes(x) => 1, _ => return Err(bad("Valore non valido.")) }),
        "scelta" => {
            let one = f["scelte"].as_array().into_iter().flatten().filter_map(Value::as_str).find(|x| x.to_lowercase() == s.to_lowercase());
            Sql::Text(one.ok_or_else(|| bad("Non è una delle scelte di questo campo."))?.into())
        }
        _ if s.chars().count() > 10_000 => return Err(bad("Il testo è troppo lungo.")),
        _ => Sql::Text(s),
    }))
}

/// The values of an item, by the number of the field.
pub fn of(c: &Connection, book: i64) -> Res<Value> {
    Ok(Value::Object(rows(c, "SELECT campo_id, valore FROM campi_valori WHERE libro_id = ?", &[Sql::Integer(book)])?.into_iter().map(|x| (x["campo_id"].to_string(), x["valore"].clone())).collect()))
}
/// Writes the values given; an empty one is taken away, one not named stays.
pub fn write(c: &Connection, book: i64, all: &Map<String, Value>) -> Res<()> {
    if all.is_empty() { return Ok(()); }
    let (fields, had) = (list(c)?, of(c, book)?);
    for (k, v) in all {
        let f = fields.iter().find(|f| f["id"].as_i64() == k.parse().ok()).ok_or_else(missing)?;
        // a choice that is no longer in the list stays where it was made
        if !had[k].is_null() && had[k] == *v { continue; }
        match value(f, v)? {
            Some(x) => c.execute("INSERT INTO main.campi_valori (campo_id, libro_id, valore) VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET valore = excluded.valore", params![f["id"].as_i64(), book, x])?,
            None => c.execute("DELETE FROM main.campi_valori WHERE campo_id = ? AND libro_id = ?", params![f["id"].as_i64(), book])?,
        };
    }
    Ok(())
}
/// The number of the field with this name, for a column of a spreadsheet.
pub fn called(c: &Connection, name: &str) -> Res<Option<i64>> {
    Ok(c.prepare_cached("SELECT id FROM campi WHERE minuscole(nome) = ?")?.query_row([text::collapse(name).to_lowercase()], |r| r.get(0)).optional()?)
}

/// `campo_3=blu`, `campo_4_da=10`, `campo_4_a=20`: what a list asks of these fields.
pub fn filter(r: &Req, w: &mut Vec<String>, p: &mut Vec<Sql>) {
    let mut keys: Vec<&String> = r.query.keys().filter(|k| k.starts_with(NAME)).collect();
    keys.sort();
    for k in keys {
        let v = text::trim(r.q(k));
        let Some(m) = re!(r"\Acampo_(\d{1,18})(_da|_a)?\z").captures(k).filter(|_| !v.is_empty()) else { continue };
        let test = match m.get(2).map(|x| x.as_str()) {
            None => "CASE f.tipo WHEN 'testo' THEN instr(piega(v.valore), piega({x})) > 0 WHEN 'numero' THEN v.valore = {n} WHEN 'si_no' THEN v.valore = CAST({x} AS INTEGER) ELSE v.valore = {x} END",
            Some("_da") => "v.valore >= CASE f.tipo WHEN 'numero' THEN {n} ELSE {x} END",
            _ => "v.valore <= CASE f.tipo WHEN 'numero' THEN {n} ELSE {x} END",
        };
        let at = p.len() + 1;
        w.push(format!("EXISTS (SELECT 1 FROM campi_valori v JOIN campi f ON f.id = v.campo_id WHERE v.libro_id = l.id AND f.id = ?{at} AND {})", test.replace("{n}", "CAST(replace({x}, ',', '.') AS REAL)").replace("{x}", &format!("?{}", at + 1))));
        p.extend([Sql::Integer(m[1].parse().unwrap_or(0)), Sql::Text(v.into())]);
    }
}
/// The order of a list by one of these fields: the items without a value are the last.
pub fn sort(by: &str, desc: &str) -> Option<String> {
    let id: i64 = by.strip_prefix(NAME)?.parse().ok()?;
    let v = format!("(SELECT valore FROM campi_valori WHERE libro_id = l.id AND campo_id = {id})");
    // in_ordine knows words only, and gives nothing for a number
    Some(format!("{v} IS NULL, CASE WHEN typeof({v}) = 'text' THEN in_ordine({v}) ELSE {v} END {desc}, l.ordine_titolo, l.id"))
}
