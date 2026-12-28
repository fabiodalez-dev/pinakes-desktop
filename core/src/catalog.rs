//! Books and what they refer to: people, publishers, genres, series, shelves, loans.
use crate::{isbn, lang, media, names, search, text, Error, Req, Res};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension, Row};
use serde_json::{json, Map, Value};

pub const ROLES: [&str; 10] = ["principale", "co-autore", "traduttore", "illustratore", "curatore", "sceneggiatore", "disegnatore", "inchiostratore", "colorista", "letterista"];

#[derive(Clone, Copy, PartialEq)]
enum Kind { Text, Int, Real, Bool, Date, Vote }
use Kind::*;

/// Columns a client may read and write directly.
const FIELDS: [(&str, Kind); 64] = [
    ("titolo", Text), ("sottotitolo", Text), ("isbn10", Text), ("isbn13", Text), ("ean", Text), ("issn", Text),
    ("anno_pubblicazione", Int), ("lingua", Text), ("original_languages", Text), ("edizione", Text), ("luogo_pubblicazione", Text),
    ("numero_pagine", Int), ("genere_id", Int), ("classificazione_dewey", Text), ("formato", Text), ("tipo_media", Text),
    ("collana_id", Int), ("numero_serie", Text), ("descrizione", Text), ("parole_chiave", Text), ("posizione_id", Int),
    ("posizione_progressiva", Int), ("copie_totali", Int), ("is_desiderata", Bool), ("desidera", Bool), ("prezzo", Real), ("value", Real),
    ("data_acquisizione", Date), ("from_where", Text), ("tipo_acquisizione", Text), ("condition_lt", Text), ("peso", Real),
    ("dimensioni", Text), ("stato_lettura", Text), ("date_started", Date), ("date_read", Date), ("pagina_corrente", Int), ("avanzamento_in", Text),
    ("rating", Vote), ("review", Text), ("private_comment", Text), ("preferito", Bool), ("durata_minuti", Int), ("interpreti", Text),
    ("sottotitoli", Text), ("classificazione_eta", Text), ("codice_regione", Text), ("tracce", Text), ("numero_catalogo", Text), ("paese", Text), ("copertina", Text), ("extra", Text), ("da_ricontrollare", Bool), ("proprietario", Text), ("firmata", Bool), ("dedica", Text), ("non_prestare", Bool), ("non_pubblicare", Bool),
    ("piattaforma", Text), ("giocatori", Text), ("personaggi", Text), ("arco", Text),
    ("created_at", Text), ("updated_at", Text),
];
/// What a catalogue notes and a shelf at home seldom needs; they live together in `extra`.
pub const DETAILS: [&str; 72] = [
    "data_pubblicazione", "physical_description", "lc_classification", "other_call_number", "lccn", "oclc",
    "barcode", "bcid", "work_id", "source", "file_url", "audio_url",
    "comment", "note_varie", "titolo_originale", "prima_uscita", "soggetti", "ambientazione",
    "periodo", "indice", "legatura", "illustrazioni", "copertinista", "bid",
    "bni", "doi", "pubblico", "generi", "stili", "tipo_uscita",
    "supporti", "velocita", "canali", "matrice", "confezione", "stampa",
    "produttori", "formato_audio", "versione_audio", "capitoli", "studio_audio", "sceneggiatura",
    "fotografia", "montaggio", "musiche", "lingue_audio", "formato_video", "proporzioni",
    "stagioni", "episodi", "data_copertina", "squadre", "luoghi", "variante",
    "colore", "modalita", "motore", "distributore", "requisiti", "meccaniche",
    "espansioni", "gioco_base", "componenti", "regole", "categoria", "materiale",
    "tecnica", "fabbricante", "modello", "seriale", "origine", "diritti",
];
const READ_ONLY: [&str; 4] = ["copertina", "extra", "created_at", "updated_at"];

/// The fields of an item, for whoever writes a program.
pub fn described() -> serde_json::Map<String, Value> {
    FIELDS.iter().map(|(k, t)| {
        let mut v = match t { Int => json!({ "type": "integer" }), Real | Vote => json!({ "type": "number" }), Bool => json!({ "type": "integer", "enum": [0, 1] }), Date => json!({ "type": "string", "format": "date" }), Text => json!({ "type": "string" }) };
        if READ_ONLY.contains(k) { v["readOnly"] = json!(true); }
        (k.to_string(), v)
    }).collect()
}
pub fn is_date(s: &str) -> bool {
    re!(r"\A[0-9]{4}-[0-9]{2}-[0-9]{2}\z").is_match(s) && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
fn bad(msg: &str, field: &str) -> Error {
    Error::new(422, msg).with(json!({ "field": field }))
}

/// "1.234,56", "1,234.56", "€ 12,50" -> number. The last separator is the decimal one.
pub fn price(s: &str) -> Res<Option<f64>> {
    if text::trim(s).is_empty() {
        return Ok(None);
    }
    match decimal(s) {
        Some(v) if v < 0.0 => Err(bad("Prezzo non valido: non può essere negativo", "prezzo")),
        Some(v) => Ok(Some(v)),
        None => Err(bad("Prezzo non valido: deve essere un numero", "prezzo")),
    }
}
pub(crate) fn decimal(s: &str) -> Option<f64> {
    let mut n: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-')).collect();
    n = match (n.rfind(','), n.rfind('.')) {
        (Some(c), Some(d)) if c > d => n.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => n.replace(',', ""),
        _ => n.replace(',', "."),
    };
    n.parse().ok().filter(|v: &f64| v.is_finite())
}

/// A vote as somebody gives it: from half a star to five, by halves. Nothing, or zero, is no vote.
pub fn vote(v: &Value, k: &str) -> Res<Option<f64>> {
    let n = match v {
        Value::Null => return Ok(None),
        Value::String(s) if text::trim(s).is_empty() => return Ok(None),
        Value::String(s) => text::trim(s).replace(',', ".").parse().unwrap_or(-1.0),
        v => v.as_f64().unwrap_or(-1.0),
    };
    if n == 0.0 { return Ok(None); }
    if !(0.5..=5.0).contains(&n) || (n * 2.0).fract() != 0.0 { return Err(bad("La valutazione va da mezza stella a 5, di mezza in mezza.", k)); }
    Ok(Some(n))
}
/// The vote of a file made elsewhere: quarters go to the nearest half, what is no vote is left out.
pub fn half(s: &str) -> Option<f64> {
    let n = text::trim(s).replace(',', ".").parse::<f64>().ok().filter(|n| (0.25..=5.0).contains(n))?;
    Some((n * 2.0).round() / 2.0)
}

fn to_sql(k: &str, kind: Kind, v: &Value) -> Res<Sql> {
    let s = match v {
        Value::Null => return Ok(if kind == Bool { Sql::Integer(0) } else { Sql::Null }),
        Value::String(s) => text::trim(s).to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => (*b as i64).to_string(),
        _ => return Err(bad("Valore non valido.", k)),
    };
    if s.is_empty() {
        return Ok(if kind == Bool { Sql::Integer(0) } else { Sql::Null });
    }
    Ok(match kind {
        Text if ["interpreti", "tracce", "personaggi"].contains(&k) => Sql::Text(text::lines(&s)),
        Text if ["sottotitoli", "codice_regione", "piattaforma", "giocatori", "arco"].contains(&k) => Sql::Text(text::collapse(&s)),
        Text if k == "classificazione_eta" => Sql::Text(text::collapse(&s).chars().take(50).collect()),
        Text => Sql::Text(s),
        Int => Sql::Integer(s.parse().map_err(|_| bad("Deve essere un numero intero.", k))?),
        Real => Sql::Real(price(&s).map_err(|e| Error { data: json!({ "field": k }), ..e })?.unwrap_or(0.0)),
        Vote => vote(v, k)?.map_or(Sql::Null, Sql::Real),
        Bool => Sql::Integer((s == "1" || s == "true") as i64),
        Date if is_date(&s) => Sql::Text(s),
        Date => return Err(bad("Data non valida.", k)),
    })
}

/// Checks identifiers and derives the missing ISBN form from the other one.
fn identifiers(b: &mut Map<String, Value>) -> Res<()> {
    let get = |b: &Map<String, Value>, k: &str| b.get(k).and_then(|v| v.as_str()).map(|s| text::trim(s).to_string()).filter(|s| !s.is_empty());
    let (ten, thirteen) = (get(b, "isbn10"), get(b, "isbn13"));
    let parse = |v: &Option<String>, len: usize, k: &str| -> Res<Option<String>> {
        match v {
            None => Ok(None),
            Some(v) => match isbn::typed(v) {
                Some(c) if c.len() == len => Ok(Some(c)),
                _ => Err(bad(if len == 10 { "ISBN-10 non valido." } else { "ISBN-13 non valido." }, k)),
            },
        }
    };
    let (mut a, mut c) = (parse(&ten, 10, "isbn10")?, parse(&thirteen, 13, "isbn13")?);
    if let (Some(x), Some(y)) = (&a, &c) {
        if isbn::to13(x).as_ref() != Some(y) {
            return Err(bad("ISBN-10 e ISBN-13 indicano due edizioni diverse.", "isbn10"));
        }
    }
    // Only a change to one of the two may fill the other: an edit that touches neither leaves both.
    if b.contains_key("isbn10") || b.contains_key("isbn13") {
        if a.is_none() {
            a = c.as_deref().and_then(isbn::to10);
        } else if c.is_none() {
            c = a.as_deref().and_then(isbn::to13);
        }
        b.insert("isbn10".into(), json!(a));
        b.insert("isbn13".into(), json!(c));
    }
    if let Some(e) = get(b, "ean") {
        b.insert("ean".into(), json!(isbn::normalize_ean(&e).ok_or_else(|| bad("Codice a barre (EAN) non valido.", "ean"))?));
    }
    if let Some(i) = get(b, "issn") {
        let c: String = i.to_uppercase().chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        if !re!(r"\A[0-9]{7}[0-9X]\z").is_match(&c) {
            return Err(bad("ISSN non valido.", "issn"));
        }
        b.insert("issn".into(), json!(format!("{}-{}", &c[..4], &c[4..])));
    }
    Ok(())
}

/// Looked for among all of them: one this person does not see is still the same one, not a second with its name.
pub fn author_id(c: &Connection, name: &str) -> Res<i64> {
    // A quoted name asks for that exact spelling, accents included.
    let exact = search::quoted_value(name);
    let n = names::unquoted(name);
    if n.is_empty() {
        return Err(bad("Il nome dell'autore è obbligatorio.", "autori"));
    }
    let key = author_key(&n);
    let mut st = c.prepare_cached("SELECT id, nome FROM main.autori WHERE chiave = ? ORDER BY nome = ? DESC, id")?;
    let found: Vec<(i64, String)> = st.query_map([&key, &n], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let hit = found.iter().find(|(_, f)| f.to_lowercase() == n.to_lowercase()).or(found.first().filter(|_| exact.is_none()));
    if let Some((id, _)) = hit {
        return Ok(*id);
    }
    c.execute("INSERT INTO main.autori (nome, chiave) VALUES (?, ?)", [&n, &key])?;
    Ok(c.last_insert_rowid())
}

pub fn author_key(n: &str) -> String {
    // "J.R.R." and "J. R. R." are the same initials
    let f = names::search_form(n).replace('.', " ");
    let mut w: Vec<&str> = f.split_whitespace().collect();
    w.sort();
    w.join(" ")
}

pub fn named_id(c: &Connection, table: &str, name: &str) -> Res<i64> {
    let n = text::decode_entities(name);
    // publishers are found whatever their accents, unless the name is quoted
    let quoted = search::quoted_value(&n).filter(|_| table == "editori");
    let tolerant = table == "editori" && quoted.is_none();
    let n = text::collapse(&quoted.unwrap_or(n));
    // the index finds the same name; only an unknown one is compared with all of them
    if let Some(id) = c.prepare_cached(&format!("SELECT id FROM main.{table} WHERE nome = ?"))?.query_row([&n], |r| r.get(0)).optional()? {
        return Ok(id);
    }
    // NOCASE folds only ASCII; compare in Rust so "ÉDITIONS" finds "Éditions".
    let mut st = c.prepare_cached(&format!("SELECT id, nome FROM main.{table}"))?;
    let rows: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let (low, plain) = (n.to_lowercase(), text::fold(&n));
    if let Some((id, _)) = rows.iter().find(|(_, x)| x.to_lowercase() == low).or_else(|| rows.iter().find(|(_, x)| tolerant && text::fold(x) == plain)) {
        return Ok(*id);
    }
    c.execute(&format!("INSERT INTO main.{table} (nome) VALUES (?)"), [&n])?;
    Ok(c.last_insert_rowid())
}

pub(crate) fn id_or_name(c: &Connection, v: &Value, table: &str) -> Res<Option<i64>> {
    if let Some(i) = v.as_i64() {
        return c.query_row(&format!("SELECT id FROM {table} WHERE id = ?"), [i], |r| r.get(0)).optional()?.map(Some)
            .ok_or_else(|| Error::new(422, "Elemento non trovato."));
    }
    let name = v.as_str().or_else(|| v["nome"].as_str()).unwrap_or("");
    if text::trim(name).is_empty() {
        return Ok(None);
    }
    Ok(Some(if table == "autori" { author_id(c, name)? } else { named_id(c, table, name)? }))
}

fn conflict(c: &Connection, b: &Map<String, Value>, own: i64) -> Res<()> {
    for k in ["isbn13", "isbn10", "ean"] {
        if let Some(v) = b.get(k).and_then(|v| v.as_str()).filter(|v| !v.is_empty()) {
            let hit: Option<(i64, String)> = c
                // the barcode of a book is its ISBN-13: the same number in either field is the same book
                .query_row(&format!("SELECT id, titolo FROM libri WHERE {} AND id <> ?2 AND deleted_at IS NULL", if k == "isbn10" { "isbn10 = ?1" } else { "(isbn13 = ?1 OR ean = ?1)" }), params![v, own], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            if let Some((id, t)) = hit {
                return Err(Error::new(409, "Hai già un libro con questo codice.").with(json!({ "field": k, "id": id, "titolo": t })));
            }
        }
    }
    Ok(())
}

/// The number of the next book put on a shelf.
pub fn end_of(c: &Connection, shelf: i64) -> Res<i64> {
    Ok(c.query_row("SELECT coalesce(max(posizione_progressiva), 0) + 1 FROM libri WHERE posizione_id = ? AND deleted_at IS NULL", [shelf], |r| r.get(0))?)
}

/// Creates (id = None) or updates a book. Absent keys are left alone.
/// `autori`: [{nome|id, ruolo}], `editori`: [name|id], `collana`: name, `posizione_id`, ...
/// The caller owns the transaction.
pub fn save(c: &Connection, id: Option<i64>, input: &Value) -> Res<i64> {
    // what changes in an item that was already there is told in its history
    crate::readers::firm(c, id, || match id.filter(|_| crate::story::tells(input)) { Some(i) => crate::story::around(c, i, || stored(c, id, input)), None => stored(c, id, input) })
}
fn stored(c: &Connection, id: Option<i64>, input: &Value) -> Res<i64> {
    let mut b = input.as_object().cloned().ok_or_else(|| Error::new(400, "Dati non validi."))?;
    let old = match id {
        Some(i) => Some(get(c, i)?),
        None => None,
    };
    let titled = b.get("titolo").and_then(|v| v.as_str()).is_some_and(|t| !text::trim(t).is_empty());
    if (id.is_none() || b.contains_key("titolo")) && !titled {
        return Err(bad("Il titolo è obbligatorio.", "titolo"));
    }
    if b.get("titolo").and_then(|v| v.as_str()).is_some_and(|t| text::trim(t).chars().count() > 255) {
        return Err(bad("Il titolo può avere al massimo 255 caratteri.", "titolo"));
    }
    identifiers(&mut b)?;
    if crate::readers::who().limited {
        // a code that is of an item kept from them is left out: a refusal would tell that the item is there
        for k in ["isbn13", "isbn10", "ean"] {
            if let Some(v) = b.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()) {
                if c.query_row("SELECT EXISTS (SELECT 1 FROM main.libri m WHERE (m.isbn13 = ?1 OR m.isbn10 = ?1 OR m.ean = ?1) AND m.deleted_at IS NULL AND m.id NOT IN (SELECT id FROM libri))", [v], |r| r.get(0))? { b.insert(k.into(), Value::Null); }
            }
        }
    }
    conflict(c, &b, id.unwrap_or(0))?;
    if let Some(l) = b.get("lingua").and_then(|v| v.as_str()) {
        let l = lang::normalize(l);
        b.insert("lingua".into(), json!(l));
    }
    if let Some(d) = b.get("descrizione").and_then(|v| v.as_str()) {
        let d = text::html_to_plain(d);
        b.insert("descrizione".into(), json!(d));
    }
    if let Some(d) = b.get("classificazione_dewey").and_then(|v| v.as_str()).map(text::trim).filter(|d| !d.is_empty()) {
        if !crate::dewey::is_valid(d) {
            return Err(bad("Codice Dewey non valido.", "classificazione_dewey"));
        }
    }
    if b.contains_key("tipo_media") || (id.is_none() && b.contains_key("formato")) {
        let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        b.insert("tipo_media".into(), json!(crate::types::find(c, &s("tipo_media"))?.unwrap_or_else(|| media::resolve(&s("formato"), "").into())));
    }
    if let Some(s) = b.get("stato_lettura").and_then(|v| v.as_str()) {
        if !["da_leggere", "in_lettura", "letto", "abbandonato"].contains(&s) {
            return Err(bad("Valore non valido.", "stato_lettura"));
        }
    }
    if let Some(col) = b.remove("collana") {
        let i = id_or_name(c, &col, "collane")?;
        // a catalogue says how many issues a series has: that is what the missing ones are counted on
        if let Some(n) = b.get("collana_volumi").and_then(Value::as_i64).filter(|n| (1..=9999).contains(n)) { c.execute("UPDATE main.collane SET volumi = ? WHERE id = ? AND volumi IS NULL", params![n, i])?; }
        b.insert("collana_id".into(), json!(i));
    }
    for (k, t) in [("genere_id", "generi"), ("posizione_id", "posizioni")] {
        if let Some(v) = b.get(k).filter(|v| !v.is_null() && *v != "") {
            let n = v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
            if c.query_row(&format!("SELECT 1 FROM {t} WHERE id = ?"), [n], |_| Ok(())).optional()?.is_none() {
                return Err(bad("Elemento non trovato.", k));
            }
        }
    }
    // A wanted book is one I do not own yet, so it has no copies; an owned one has at least one.
    let int = |b: &Map<String, Value>, k: &str| b.get(k).and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).or_else(|| v.as_bool().map(|x| x as i64)));
    let was = |k: &str| old.as_ref().and_then(|o| o[k].as_i64());
    let wanted = int(&b, "is_desiderata").or(was("is_desiderata")).unwrap_or(0) == 1;
    let copies = int(&b, "copie_totali").or(was("copie_totali")).unwrap_or(1);
    if copies > 2000 {
        return Err(bad("Il numero di copie non è valido.", "copie_totali"));
    }
    let copies = if wanted { 0 } else { copies.max(1) };
    if let Some(i) = id {
        let out = open_loans(c, i)?;
        if copies < out {
            return Err(Error::new(409, "Ci sono più copie prestate di quelle che resterebbero.").with(json!({ "field": "copie_totali", "prestate": out })));
        }
    }
    b.insert("copie_totali".into(), json!(copies));
    b.insert("is_desiderata".into(), json!(wanted as i64));
    // who writes down a wish is the one who wants it
    if wanted && was("is_desiderata") != Some(1) { b.entry("desidera").or_insert(json!(1)); }
    // Finishing or starting a book today is the common case: fill the date nobody typed.
    if let Some(s) = b.get("stato_lettura").and_then(|v| v.as_str()).map(String::from) {
        let changed = old.as_ref().is_none_or(|o| o["stato_lettura"] != json!(s)) && id.is_some();
        let has = |b: &Map<String, Value>, k: &str| b.get(k).map(|v| !v.is_null() && v != "").unwrap_or_else(|| old.as_ref().is_some_and(|o| !o[k].is_null()));
        // started again after it had ended: the time before stays in the diary, the page begins from the first
        if changed && s == "in_lettura" && old.as_ref().is_some_and(|o| !o["date_read"].is_null() || o["stato_lettura"] != "da_leggere") {
            for (k, v) in [("date_started", json!(today())), ("date_read", Value::Null), ("pagina_corrente", Value::Null)] { b.entry(k).or_insert(v); }
        }
        if changed && s == "in_lettura" && !has(&b, "date_started") {
            b.insert("date_started".into(), json!(today()));
        }
        if changed && s == "letto" && !has(&b, "date_read") {
            b.insert("date_read".into(), json!(today()));
        }
    }
    let eff = |k: &str| match b.get(k) {
        Some(v) => v.as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from),
        None => old.as_ref().and_then(|o| o[k].as_str().map(String::from)),
    };
    if let (Some(a), Some(z)) = (eff("date_started"), eff("date_read")) {
        if is_date(&a) && is_date(&z) && z < a {
            return Err(bad("La data di fine lettura precede quella di inizio.", "date_read"));
        }
    }

    // A book put on a shelf goes to its end, one taken off loses its number.
    let place = |v: Option<&Value>| v.and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())));
    if b.contains_key("posizione_id") && !b.contains_key("posizione_progressiva") {
        let (new, had) = (place(b.get("posizione_id")), was("posizione_id"));
        if new != had || (new.is_some() && was("posizione_progressiva").is_none()) {
            let n: Option<i64> = new.map(|p| end_of(c, p)).transpose()?;
            b.insert("posizione_progressiva".into(), json!(n));
        }
    }

    // another way to say where one is: the point stays the same when both can be counted
    if let Some(u) = b.get("avanzamento_in").map(|v| v.as_str().unwrap_or("").to_string()) {
        if !["pagine", "percento", "minuti"].contains(&u.as_str()) { return Err(bad("Valore non valido.", "avanzamento_in")); }
        let all = |u: &str| match u { "percento" => Some(100), "minuti" => int(&b, "durata_minuti").or(was("durata_minuti")), _ => int(&b, "numero_pagine").or(was("numero_pagine")) }.filter(|n| *n > 0);
        let had = old.as_ref().and_then(|o| o["avanzamento_in"].as_str()).unwrap_or("pagine");
        if u != had && !b.contains_key("pagina_corrente") {
            let at = was("pagina_corrente").zip(all(had)).zip(all(&u)).map(|((n, a), z)| (n as f64 * z as f64 / a as f64).round() as i64);
            b.insert("pagina_corrente".into(), json!(at));
        }
    }
    // what is heard or seen has no pages
    if old.is_none() && !b.contains_key("avanzamento_in") && !b.contains_key("pagina_corrente") && ["audiolibro", "dvd"].contains(&b.get("tipo_media").and_then(|v| v.as_str()).unwrap_or("")) { b.insert("avanzamento_in".into(), json!("minuti")); }
    let percent = b.get("avanzamento_in").or(old.as_ref().map(|o| &o["avanzamento_in"])).is_some_and(|u| *u == "percento");
    let zero = |v: Option<&Value>| v.is_some_and(|v| *v == 0 || v.as_str().is_some_and(|s| s.trim() == "0"));
    if zero(b.get("numero_pagine")) { b.insert("numero_pagine".into(), Value::Null); }
    let (mut cols, mut vals) = (vec![], vec![]);
    for (k, kind) in FIELDS.iter().filter(|(k, _)| !READ_ONLY.contains(k)) {
        if let Some(v) = b.get(*k) {
            cols.push(*k);
            vals.push(to_sql(k, *kind, v)?);
        }
    }
    if let Some(v) = vals.iter().zip(&cols).find_map(|(v, k)| match (*k, v) {
        ("numero_pagine" | "pagina_corrente", Sql::Integer(n)) if *n < 0 => Some(*k),
        ("pagina_corrente", Sql::Integer(n)) if percent && *n > 100 => Some(*k),
        ("durata_minuti", Sql::Integer(n)) if !(1..=65535).contains(n) => Some(*k),
        ("anno_pubblicazione", Sql::Integer(n)) if !(-9999..=9999).contains(n) => Some(*k),
        _ => None,
    }) {
        return Err(bad("Valore non valido.", v));
    }
    // what is of the person and not of the item goes where it is kept
    let (mut own, mut own_vals) = (vec![], vec![]);
    if crate::readers::id().is_some() {
        for k in crate::readers::OWN.map(|x| x.0) {
            if let Some(i) = cols.iter().position(|x| *x == k) { own.push(cols.remove(i)); own_vals.push(vals.remove(i)); }
        }
        if wanted && was("is_desiderata") != Some(1) { cols.push("desidera"); vals.push(Sql::Integer(0)); }
    }
    let id = match id {
        None => {
            let q = format!("INSERT INTO main.libri ({}) VALUES ({})", cols.join(","), vec!["?"; cols.len()].join(","));
            c.execute(&q, params_from_iter(vals))?;
            c.last_insert_rowid()
        }
        Some(i) => {
            let set: Vec<String> = cols.iter().map(|k| format!("{k} = ?")).collect();
            vals.push(Sql::Integer(i));
            c.execute(&format!("UPDATE main.libri SET {}, updated_at = datetime('now') WHERE id = ?", set.join(",")), params_from_iter(vals))?;
            // with another title or code the catalogues may know it after all
            if ["titolo", "isbn10", "isbn13", "ean", "numero_catalogo", "autori"].iter().any(|k| b.get(*k).is_some_and(|v| old.as_ref().is_none_or(|o| *k == "autori" || o[*k] != *v))) {
                c.execute("UPDATE main.libri SET cercato_il = NULL WHERE id = ?", [i])?;
            }
            i
        }
    };
    crate::readers::write(c, id, &own, own_vals)?;
    if let Some(a) = b.get("autori").and_then(|v| v.as_array()) {
        c.execute("DELETE FROM main.libri_autori WHERE libro_id = ?", [id])?;
        let mut seen: Vec<(i64, String)> = vec![];
        for (n, x) in a.iter().enumerate() {
            let role = x["ruolo"].as_str().unwrap_or("principale");
            if !ROLES.contains(&role) {
                return Err(bad("Ruolo non valido.", "autori"));
            }
            let Some(aid) = id_or_name(c, if x["id"].is_i64() { &x["id"] } else { x }, "autori")? else { continue };
            // Author and co-author are the same credit twice; other roles add up.
            let creator = |r: &str| r == "principale" || r == "co-autore";
            if seen.iter().any(|(i, r)| *i == aid && (r == role || (creator(r) && creator(role)))) {
                continue;
            }
            c.execute("INSERT INTO main.libri_autori VALUES (?, ?, ?, ?)", params![id, aid, role, n as i64])?;
            seen.push((aid, role.into()));
        }
    }
    if let Some(e) = b.get("editori").and_then(|v| v.as_array()) {
        c.execute("DELETE FROM main.libri_editori WHERE libro_id = ?", [id])?;
        for (n, x) in e.iter().enumerate() {
            if let Some(eid) = id_or_name(c, if x["id"].is_i64() { &x["id"] } else { x }, "editori")? {
                c.execute("INSERT OR IGNORE INTO main.libri_editori VALUES (?, ?, ?)", params![id, eid, n as i64])?;
            }
        }
    }
    if let Some(x) = b.get("extra").and_then(|x| x.as_object()) {
        // what the form does not show stays as it was
        let had: String = c.query_row("SELECT extra FROM libri WHERE id = ?", [id], |r| r.get(0))?;
        let mut all: serde_json::Map<String, Value> = serde_json::from_str(&had).unwrap_or_default();
        for k in DETAILS {
            let Some(v) = x.get(k) else { continue };
            let v = text::trim(v.as_str().unwrap_or(""));
            if v.chars().count() > if ["comment", "note_varie", "indice"].contains(&k) { 20_000 } else { 500 } { return Err(bad("Valore non valido.", &format!("extra_{k}"))); }
            if k.ends_with("_url") && !v.is_empty() && !(v.starts_with("https://") || v.starts_with("http://")) { return Err(bad("L'indirizzo deve iniziare con http:// o https://", &format!("extra_{k}"))); }
            if v.is_empty() { all.remove(k); } else { all.insert(k.into(), json!(v)); }
        }
        c.execute("UPDATE main.libri SET extra = ? WHERE id = ?", params![Value::Object(all).to_string(), id])?;
    }
    if let Some(n) = b.get("identificatori").filter(|n| n.is_object()) { crate::services::save_numbers(c, id, n)?; }
    if let Some(v) = b.get("campi").and_then(Value::as_object) { crate::fields::write(c, id, v)?; }
    if let Some(t) = b.get("tag").filter(|t| t.is_array()) { crate::tags::set(c, id, t)?; }
    if let Some(a) = b.get("altre_collane").and_then(|v| v.as_array()) {
        c.execute("DELETE FROM main.libri_collane WHERE libro_id = ?", [id])?;
        for x in a {
            let Some(s) = id_or_name(c, if x["id"].is_i64() { &x["id"] } else { x }, "collane")? else { continue };
            c.execute("INSERT OR IGNORE INTO main.libri_collane VALUES (?, ?, ?)", params![id, s, x["numero_serie"].as_str().map(text::trim).filter(|s| !s.is_empty())])?;
        }
    }
    first_series(c, id)?;
    crate::exemplars::fit(c, id, copies)?;
    // what is in the house is on its way no more: the day it was ordered stays, with the shop and the price
    if !wanted { c.execute("UPDATE main.libri SET acquisto = '', atteso_il = NULL WHERE id = ? AND (acquisto <> '' OR atteso_il IS NOT NULL)", [id])?; }
    reindex(c, id)?;
    if old.is_none() || ["stato_lettura", "date_started", "date_read", "rating"].iter().any(|k| b.contains_key(*k)) {
        crate::diary::follow(c, id, old.as_ref(), b.contains_key("rating"))?;
        if b.get("stato_lettura").is_some_and(|s| old.as_ref().is_some_and(|o| &o["stato_lettura"] != s)) {
            crate::browse::leave_lists(c, id)?;
        }
    }
    Ok(id)
}

/// Rebuilds the derived search and sort columns of one book.
pub fn reindex(c: &Connection, id: i64) -> Res<()> {
    let b = get_any(c, id)?;
    let mut parts: Vec<String> = ["titolo", "sottotitolo", "isbn10", "isbn13", "ean", "issn", "parole_chiave", "descrizione", "collana", "classificazione_dewey", "genere", "luogo_pubblicazione", "interpreti", "tracce", "numero_catalogo", "piattaforma", "personaggi", "arco"]
        .iter().filter_map(|k| b[*k].as_str().map(String::from)).collect();
    for a in b["autori"].as_array().into_iter().flatten() {
        for n in ["nome", "pseudonimo"].iter().filter_map(|k| a[*k].as_str()) {
            parts.extend([n.to_string(), names::invert(n)]);
        }
    }
    for k in DETAILS {
        if !matches!(k, "source" | "file_url" | "audio_url" | "note_varie" | "seriale" | "bcid" | "barcode" | "other_call_number") {
            parts.extend(b["extra"][k].as_str().map(String::from));
        }
    }
    parts.extend(b["anno_pubblicazione"].as_i64().map(|y| y.to_string()));
    // the other series, and the codes written on the copies
    parts.extend(c.prepare_cached("SELECT s.nome FROM libri_collane j JOIN collane s ON s.id = j.collana_id WHERE j.libro_id = ?1 UNION ALL SELECT etichetta FROM copie WHERE libro_id = ?1 AND etichetta IS NOT NULL")?.query_map([id], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?);
    parts.extend(b["editori"].as_array().into_iter().flatten().filter_map(|e| e["nome"].as_str().map(String::from)));
    // A separator no query can contain, so a phrase never matches across two fields.
    let all = parts.join("\u{1f}");
    let first = b["autori"].as_array().and_then(|a| ["principale", "co-autore", "sceneggiatore", "disegnatore"].iter().find_map(|r| a.iter().find(|a| a["ruolo"] == *r))).and_then(|a| a["pseudonimo"].as_str().filter(|p| !p.is_empty()).or(a["nome"].as_str()).map(names::invert)).unwrap_or_default();
    let danish = crate::db::setting(c, "lingua")?.as_deref() == Some("da");
    let title = text::sort_key(b["titolo"].as_str().unwrap_or(""), danish);
    let title = re!(r"^(?:(?:il|lo|la|i|gli|le|un|uno|una|the|an?|les?|une|der|die|das|ein|eine|den|det|en|et) |l')").replace(&title, "").into_owned();
    c.execute("UPDATE main.libri SET cerca = ?, cerca_fold = ?, ordine_autore = ?, ordine_titolo = ?, opera = ? WHERE id = ?",
        params![all.to_lowercase(), text::fold(&all), text::sort_key(&first, danish), title, crate::works::key(&b), id])?;
    Ok(())
}

pub fn reindex_where(c: &Connection, sql: &str, p: i64) -> Res<()> {
    let ids: Vec<i64> = c.prepare(sql)?.query_map([p], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for i in ids {
        c.execute("UPDATE main.libri SET updated_at = datetime('now') WHERE id = ? AND deleted_at IS NULL", [i])?;
        reindex(c, i)?;
    }
    Ok(())
}

pub(crate) fn row_json(r: &Row) -> rusqlite::Result<Value> {
    let mut m = Map::new();
    for (i, n) in r.as_ref().column_names().enumerate() {
        use rusqlite::types::ValueRef as V;
        m.insert(n.to_string(), match r.get_ref(i)? {
            V::Null => Value::Null,
            V::Integer(x) => json!(x),
            V::Real(x) => json!(x),
            V::Text(t) => json!(String::from_utf8_lossy(t)),
            V::Blob(_) => Value::Null,
        });
    }
    Ok(Value::Object(m))
}

pub fn rows(c: &Connection, sql: &str, p: &[Sql]) -> Res<Vec<Value>> {
    Ok(c.prepare(sql)?.query_map(params_from_iter(p), row_json)?.collect::<Result<_, _>>()?)
}

// Titles, not copies: a title may be both lent out and still on the shelf.
const PRESENT: &str = "l.copie_totali - (SELECT count(*) FROM copie k WHERE k.libro_id = l.id AND k.stato = 'persa')";
const LENT: &str = "(SELECT count(*) FROM prestiti x WHERE x.libro_id = l.id AND x.data_restituzione IS NULL)";
pub(crate) fn available() -> String { format!("l.is_desiderata = 0 AND {PRESENT} > {LENT}") }

fn select() -> String {
    let f: Vec<String> = FIELDS.iter().map(|(k, _)| format!("l.{k}")).collect();
    format!("SELECT l.id, {}, l.deleted_at, col.nome AS collana, g.nome AS genere, \
        p.percorso AS posizione, CASE WHEN p.id IS NULL THEN NULL ELSE json_object('stanza', p.stanza, 'scaffale', p.scaffale, 'mensola', p.mensola, 'percorso', p.percorso) END AS scaffale_, \
        {LENT} AS prestate, {PRESENT} AS copie_presenti \
        FROM libri l LEFT JOIN collane col ON col.id = l.collana_id LEFT JOIN generi g ON g.id = l.genere_id LEFT JOIN posizioni p ON p.id = l.posizione_id ", f.join(", "))
}

fn relations(c: &Connection, b: &mut Value) -> Res<()> {
    let id = b["id"].as_i64().unwrap_or(0);
    // asked again for every row of a list: the two questions are kept ready
    let of = |sql: &str| -> Res<Vec<Value>> { Ok(c.prepare_cached(sql)?.query_map([id], row_json)?.collect::<Result<_, _>>()?) };
    b["autori"] = json!(of("SELECT a.id, a.nome, a.pseudonimo, la.ruolo FROM libri_autori la JOIN autori a ON a.id = la.autore_id WHERE la.libro_id = ? ORDER BY la.ordine, a.id")?);
    b["editori"] = json!(of("SELECT e.id, e.nome FROM libri_editori le JOIN editori e ON e.id = le.editore_id WHERE le.libro_id = ? ORDER BY le.ordine, e.id")?);
    if let Some(x) = b["extra"].as_str() {
        b["extra"] = serde_json::from_str(x).unwrap_or(json!({}));
    }
    Ok(())
}

pub fn get_any(c: &Connection, id: i64) -> Res<Value> {
    let mut b = c.query_row(&format!("{} WHERE l.id = ?", select()), [id], row_json).optional()?.ok_or_else(|| Error::new(404, "Libro non trovato."))?;
    relations(c, &mut b)?;
    Ok(b)
}

pub fn get(c: &Connection, id: i64) -> Res<Value> {
    let mut b = get_any(c, id)?;
    if !b["deleted_at"].is_null() {
        return Err(Error::new(404, "Libro non trovato."));
    }
    b["identificatori"] = crate::services::numbers(c, id)?;
    b["altre_collane"] = json!(rows(c, "SELECT s.id, s.nome, j.numero_serie FROM libri_collane j JOIN collane s ON s.id = j.collana_id WHERE j.libro_id = ? ORDER BY in_ordine(s.nome)", &[Sql::Integer(id)])?);
    b["raccolte"] = json!(crate::collections::holding(c, id)?);
    b["tag"] = json!(crate::tags::of(c, id)?);
    b["campi"] = crate::fields::of(c, id)?;
    b["documenti"] = json!(crate::attachments::of(c, id)?);
    b["digitali"] = json!(crate::digital::of(c, id)?);
    b["invii"] = json!(crate::ereaders::of(c, id)?);
    b["esemplari"] = json!(crate::exemplars::list(c, id)?);
    b["collegamenti"] = json!(crate::services::links(&b["identificatori"], b["isbn13"].as_str().or(b["isbn10"].as_str())));
    if let Some(p) = crate::jellyfin::page(c, &b["identificatori"]["jellyfin"])? { b["collegamenti"].as_array_mut().unwrap().push(p); }
    b["valutazioni"] = json!(crate::services::votes(c, id)?);
    b["genere_percorso"] = json!(rows(c, "WITH RECURSIVE t(id, nome, parent_id, n) AS (SELECT id, nome, parent_id, 0 FROM generi WHERE id = ?1 UNION ALL SELECT g.id, g.nome, g.parent_id, n + 1 FROM generi g JOIN t ON g.id = t.parent_id WHERE n < 20) SELECT id, nome FROM t ORDER BY n DESC", &[b["genere_id"].as_i64().map(Sql::Integer).unwrap_or(Sql::Null)])?);
    Ok(b)
}

/// WHERE clause shared by the list, the export and the facets.
pub(crate) fn filter(c: &Connection, r: &Req) -> Res<(String, Vec<Sql>)> {
    // what left for good is put aside as the bin does, and is not of the bin: it has a page of its own (leave.rs)
    let mut w: Vec<String> = vec![if r.q("cestino") == "1" { "l.deleted_at IS NOT NULL AND l.uscito = 0" } else { "l.deleted_at IS NULL" }.into()];
    let mut p: Vec<Sql> = vec![];
    // a dynamic collection is a search with a name: its filters are read like the ones asked for, and both must hold
    match crate::collections::asked(c, r)? {
        Some(rules) => { narrow(&rules, &mut w, &mut p)?; narrow(&Req { method: String::new(), path: String::new(), query: r.query.iter().filter(|x| x.0 != "raccolta").map(|(k, v)| (k.clone(), v.clone())).collect(), body: vec![] }, &mut w, &mut p)?; }
        None => narrow(r, &mut w, &mut p)?,
    }
    Ok((format!("WHERE {}", w.join(" AND ")), p))
}
/// What one request asks of the items, added to what is asked already.
fn narrow(r: &Req, w: &mut Vec<String>, p: &mut Vec<Sql>) -> Res<()> {
    // what somebody wrote for themselves is not told to who only looks, not even by finding the item
    let mine = r.q("pubblici") != "1";
    // the e-reader of who only looks: the files are theirs to open, what others wrote for themselves is not theirs to find.
    // It only narrows, so a phone gains nothing by asking for it
    let told = mine && r.q("riservati") != "0";
    let own = |test: &str| if told { format!(" OR EXISTS (SELECT 1 FROM campi_valori v WHERE v.libro_id = l.id AND {}) OR EXISTS (SELECT 1 FROM libri_tag j JOIN tag v ON v.id = j.tag_id WHERE j.libro_id = l.id AND {})", test.replace('X', "v.valore"), test.replace('X', "v.nome")) } else { String::new() };
    if told { crate::fields::filter(r, w, p); }
    for t in search::terms(crate::desk::bare(r.q("q"))) {
        // An ISBN typed with dashes finds the compact form, and either form finds the other.
        let v = if t.exact { (None, None) } else { isbn::typed(&t.term).map(|i| isbn::variants(&i)).unwrap_or_default() };
        if let Some(m) = re!(r"(?i)\Alib-0*(\d{1,12})(?:-\d{1,4})?\z").captures(&t.term) {
            // the barcode on a label printed here
            w.push("l.id = ?".into());
            p.push(Sql::Integer(m[1].parse().unwrap_or(0)));
        } else if v != (None, None) {
            w.push("(l.isbn10 = ? OR l.isbn13 = ? OR l.ean = ?)".into());
            p.extend([v.0, v.1.clone(), v.1].map(|x| x.map(Sql::Text).unwrap_or(Sql::Null)));
        } else if t.exact {
            let at = format!("?{}", p.len() + 1);
            w.push(format!("(parola(l.cerca, {at}){})", own(&format!("parola(minuscole(X), {at})"))));
            p.push(Sql::Text(t.term.to_lowercase()));
        } else {
            let at = format!("?{}", p.len() + 1);
            w.push(format!("(instr(l.cerca_fold, {at}) > 0{})", own(&format!("instr(piega(X), {at}) > 0"))));
            p.push(Sql::Text(text::fold(&t.term)));
        }
    }
    let int = |k: &str| -> Res<Option<i64>> {
        if r.q(k).is_empty() { return Ok(None); }
        r.q(k).parse().map(Some).map_err(|_| bad("Valore non valido.", k))
    };
    for (k, sql) in [
        ("autore", "EXISTS (SELECT 1 FROM libri_autori x WHERE x.libro_id = l.id AND x.autore_id = ?)"),
        ("editore", "EXISTS (SELECT 1 FROM libri_editori x WHERE x.libro_id = l.id AND x.editore_id = ?)"),
        // a series and a place bring the ones inside them, a place also the second copies that stand there
        ("collana", "l.id IN (WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM collane g JOIN t ON g.parent_id = t.id) SELECT x.id FROM libri x JOIN t ON t.id = x.collana_id UNION SELECT j.libro_id FROM libri_collane j JOIN t ON t.id = j.collana_id)"),
        ("posizione", "l.id IN (WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM posizioni g JOIN t ON g.parent_id = t.id) SELECT x.id FROM libri x JOIN t ON t.id = x.posizione_id UNION SELECT k.libro_id FROM copie k JOIN t ON t.id = k.posizione_id)"),
        // what lies in a place itself, without the places inside it
        ("posto", "l.id IN (WITH x(p) AS (SELECT ?) SELECT id FROM libri, x WHERE posizione_id = p UNION SELECT libro_id FROM copie, x WHERE posizione_id = p)"),
        ("raccolta", "l.id IN (SELECT libro_id FROM raccolte_libri WHERE raccolta_id = ?)"), ("tag", "l.id IN (SELECT libro_id FROM libri_tag WHERE tag_id = ?)"),
        ("anno_da", "l.anno_pubblicazione >= ?"), ("anno_a", "l.anno_pubblicazione <= ?"),
        ("genere", "l.genere_id IN (WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM generi g JOIN t ON g.parent_id = t.id) SELECT id FROM t)"),
    ] {
        if let Some(v) = int(k)?.filter(|_| told || k != "tag") {
            w.push(sql.into());
            p.push(Sql::Integer(v));
        }
    }
    if let Some(v) = vote(&json!(r.q("voto")), "voto")? { w.push("l.rating >= ?".into()); p.push(Sql::Real(v)); }
    for (k, sql) in [("stato", "l.stato_lettura = ?"), ("media", "l.tipo_media = ?")] {
        if !r.q(k).is_empty() {
            w.push(sql.into());
            p.push(Sql::Text(r.q(k).into()));
        }
    }
    if !r.q("lingua").is_empty() {
        w.push("instr(', ' || l.lingua || ',', ', ' || ? || ',') > 0".into());
        p.push(Sql::Text(r.q("lingua").into()));
    }
    if !r.q("dewey").is_empty() {
        // 800 covers 8xx, 850 covers 85x, 853 covers 853.9
        let d = r.q("dewey");
        let prefix = match crate::dewey::level(d) { Some(1) => &d[..1], Some(2) => &d[..2], _ => d };
        w.push("substr(l.classificazione_dewey, 1, ?) = ?".into());
        p.extend([Sql::Integer(prefix.len() as i64), Sql::Text(prefix.into())]);
    }
    match r.q("desiderata") { "1" => w.push("l.is_desiderata = 1 AND l.desidera = 1".into()), "casa" => w.push("l.is_desiderata = 1".into()), "0" => w.push("l.is_desiderata = 0".into()), _ => {} }
    // a wish that was ordered: where it is on its way from the shop, and whether it should already be here
    match r.q("acquisto") {
        "" => {}
        "ordinato" | "in_arrivo" | "tutti" | "ritardo" | "nessuno" if !mine => {}
        "ordinato" | "in_arrivo" => { w.push("l.is_desiderata = 1 AND l.acquisto = ?".into()); p.push(Sql::Text(r.q("acquisto").into())); }
        "tutti" => w.push(crate::orders::OPEN.into()),
        "ritardo" => w.push(crate::orders::LATE.into()),
        "nessuno" => w.push("l.is_desiderata = 1 AND l.acquisto = ''".into()),
        _ => return Err(bad("Valore non valido.", "acquisto")),
    }
    // where something was bought is not told to who only looks
    if mine && !r.q("negozio").is_empty() { w.push(format!("{} = ?", crate::budget::SHOP)); p.push(Sql::Text(crate::budget::shop(r.q("negozio")))); }
    if mine && r.q("senza_negozio") == "1" { w.push(format!("{} = ''", crate::budget::SHOP)) }
    if r.q("preferiti") == "1" { w.push("l.preferito = 1".into()) }
    // what an e-reader can open: who only looks is not told which items have a file
    if mine && r.q("per_lettore") == "1" { w.push(crate::opds::HAS.into()) }
    if r.q("disponibili") == "1" { w.push(available()); }
    if r.q("prestati") == "1" { w.push("EXISTS (SELECT 1 FROM prestiti x WHERE x.libro_id = l.id AND x.data_restituzione IS NULL)".into()) }
    if r.q("da_ricontrollare") == "1" { w.push("l.da_ricontrollare = 1".into()) }
    if r.q("senza_copertina") == "1" { w.push("l.copertina IS NULL".into()) }
    // what a record does not say: the same words the page of the figures counts with
    for (k, sql) in crate::figures::GAPS { if r.q(k) == "1" { w.push((*sql).into()) } }
    // when it came into the house: the day written, or else the one it was added here
    for (k, op) in [("entrati_da", ">="), ("entrati_a", "<=")] {
        if r.q(k).is_empty() { continue; }
        if !is_date(r.q(k)) { return Err(bad("Data non valida.", k)); }
        w.push(format!("{} {op} ?", crate::figures::CAME));
        p.push(Sql::Text(r.q(k).into()));
    }
    // what was paid is not told to who only looks
    if mine && r.q("con_prezzo") == "1" { w.push(format!("{} > 0", crate::figures::PAID)) }
    if r.q("senza_posizione") == "1" { w.push("l.posizione_id IS NULL AND l.is_desiderata = 0".into()) }
    // read, heard or seen in so many hours, at the pace of who reads
    if !r.q("ore").is_empty() {
        let h = r.q("ore").replace(',', ".").parse::<f64>().ok().filter(|h| *h > 0.0 && *h <= 10_000.0).ok_or_else(|| bad("Valore non valido.", "ore"))?;
        w.push(format!("{} <= ?", crate::reading::left()));
        p.push(Sql::Real(h * 60.0 + 0.5));
    }
    if r.query.contains_key("ids") {
        // An explicit selection with nothing valid in it selects nothing, never everything.
        let ids: Vec<String> = r.q("ids").split(',').filter_map(|s| s.trim().parse::<i64>().ok()).map(|i| i.to_string()).collect();
        w.push(format!("l.id IN ({})", if ids.is_empty() { "NULL".into() } else { ids.join(",") }));
    }
    Ok(())
}

pub fn list(c: &Connection, r: &Req, all: bool) -> Res<Value> {
    let (w, p) = filter(c, r)?;
    let total: i64 = c.query_row(&format!("SELECT count(*) FROM libri l {w}"), params_from_iter(&p), |x| x.get(0))?;
    // nobody orders a dynamic collection by hand: it stands in the order its rules ask for
    let ruled = if r.q("sort") == "raccolta" { crate::collections::asked(c, r)? } else { None };
    let by = ruled.as_ref().unwrap_or(r);
    let desc = if by.q("dir") == "desc" { "DESC" } else { "ASC" };
    // in a series of its own an item has the number it has there, not the one of its first series
    let number = r.q("collana").parse::<i64>().map_or("l.numero_serie".into(), |s| format!("CASE WHEN l.collana_id = {s} THEN l.numero_serie ELSE coalesce((SELECT numero_serie FROM libri_collane WHERE libro_id = l.id AND collana_id = {s}), l.numero_serie) END"));
    // and it stands under the name of that series, not under the one of its first
    let name = r.q("collana").parse::<i64>().map_or("col.nome".into(), |s| format!("CASE WHEN EXISTS (SELECT 1 FROM libri_collane WHERE libro_id = l.id AND collana_id = {s}) THEN (SELECT nome FROM collane WHERE id = {s}) ELSE col.nome END"));
    // the orders on their way: the one expected first comes first, the ones that say no day last
    let expected = "l.atteso_il IS NULL, l.atteso_il, l.ordinato_il IS NULL, l.ordinato_il, l.id";
    // an order says what it goes by: who only looks is not told when an order arrives, nor, without a name here, when a book was finished
    let looks = r.q("pubblici") == "1";
    let order = match by.q("sort") {
        "atteso" if !looks => expected.into(),
        "" if !looks && !["", "nessuno"].contains(&r.q("acquisto")) => expected.into(),
        "raccolta" => format!("(SELECT ordine FROM raccolte_libri WHERE libro_id = l.id AND raccolta_id = {}) {desc}, l.ordine_titolo, l.id", r.q("raccolta").parse::<i64>().unwrap_or(0)),
        "titolo" => format!("l.ordine_titolo {desc}, l.id {desc}"),
        "autore" => format!("l.ordine_autore = '', l.ordine_autore {desc}, l.ordine_titolo, l.id"),
        "anno" => format!("l.anno_pubblicazione IS NULL, l.anno_pubblicazione {desc}, l.ordine_titolo, l.id"),
        "voto" => format!("l.rating IS NULL, l.rating {desc}, l.ordine_titolo, l.id"),
        "imdb" => format!("(SELECT valore FROM valutazioni v WHERE v.libro_id = l.id AND v.fonte = 'imdb') IS NULL, (SELECT valore FROM valutazioni v WHERE v.libro_id = l.id AND v.fonte = 'imdb') {desc}, l.ordine_titolo, l.id"),
        "letto" if !looks || crate::readers::id().is_some() => format!("l.date_read IS NULL, l.date_read {desc}, l.id"),
        "collana" => format!("{name} IS NULL, in_ordine({name}) {desc}, CASE WHEN {number} GLOB '[0-9]*' THEN 0 WHEN coalesce({number}, '') <> '' THEN 1 ELSE 2 END, CAST({number} AS REAL) {desc}, {number} {desc}, l.id"),
        "posizione" => format!("l.posizione_id IS NULL, in_ordine(posizione) {desc}, l.posizione_progressiva, l.ordine_autore, l.id"),
        "primi" => "l.id".into(),
        k if !looks && crate::fields::sort(k, desc).is_some() => crate::fields::sort(k, desc).unwrap_or_default(),
        _ => "l.id DESC".into(),
    };
    let per: i64 = r.q("per").parse().unwrap_or(48).clamp(1, 200);
    let page: i64 = r.q("page").parse().unwrap_or(1).max(1);
    let limit = if all { String::new() } else { format!("LIMIT {per} OFFSET {}", (page - 1).saturating_mul(per)) };
    let mut items = rows(c, &format!("{} {w} ORDER BY {order} {limit}", select()), &p)?;
    for b in &mut items {
        relations(c, b)?;
    }
    Ok(json!({ "items": items, "total": total, "page": page, "per": per }))
}

/// The numbers of all the items a search finds.
pub fn ids(c: &Connection, r: &Req) -> Res<Vec<i64>> {
    let (w, p) = filter(c, r)?;
    let v = c.prepare(&format!("SELECT l.id FROM libri l {w} ORDER BY l.id"))?.query_map(params_from_iter(&p), |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(v)
}

/// False when it was already in the bin.
pub fn delete(c: &Connection, id: i64) -> Res<bool> {
    if !get_any(c, id)?["deleted_at"].is_null() { return Ok(false); }
    if open_loans(c, id)? > 0 {
        return Err(Error::new(409, "Il libro è in prestito: registra prima la restituzione."));
    }
    c.execute("UPDATE main.libri SET deleted_at = datetime('now') WHERE id = ?", [id])?;
    Ok(true)
}

pub fn restore(c: &Connection, id: i64) -> Res<()> {
    let b = get_any(c, id)?;
    // what left for good comes back from its own page, which also takes away the line that says how it went
    if c.query_row("SELECT uscito FROM libri WHERE id = ?", [id], |r| r.get::<_, bool>(0))? { return Err(Error::new(404, "Libro non trovato.")); }
    conflict(c, b.as_object().unwrap(), id)?;
    c.execute("UPDATE main.libri SET deleted_at = NULL, updated_at = datetime('now') WHERE id = ?", [id])?;
    crate::exemplars::fit(c, id, b["copie_totali"].as_i64().unwrap_or(0))?;
    reindex(c, id)
}

// ---- loans to friends ------------------------------------------------------

pub fn open_loans(c: &Connection, book: i64) -> Res<i64> {
    Ok(c.query_row("SELECT count(*) FROM prestiti WHERE libro_id = ? AND data_restituzione IS NULL", [book], |r| r.get(0))?)
}

pub fn lend(c: &Connection, b: &Value) -> Res<i64> {
    let book = b["libro_id"].as_i64().ok_or_else(|| bad("Scegli un libro.", "libro_id"))?;
    let l = get(c, book)?;
    let s = |k: &str| b[k].as_str().map(text::trim).filter(|s| !s.is_empty());
    // somebody known, or the name of somebody who becomes known
    let known = match b["persona_id"].as_i64() { Some(p) => Some(crate::people::get(c, p)?), None => None };
    let who = known.as_ref().and_then(|p| p["nome"].as_str()).or(s("persona")).ok_or_else(|| bad("Scrivi a chi presti il libro.", "persona"))?;
    if l["is_desiderata"] == 1 {
        return Err(Error::new(409, "Un libro dei desideri non si può prestare."));
    }
    if l["non_prestare"] == 1 {
        return Err(Error::new(409, "Hai segnato di non prestarlo: per farlo, toglilo dalla scheda."));
    }
    let copy = crate::exemplars::free(c, book, b["copia_id"].as_i64().or_else(|| s("copia_id").and_then(|s| s.parse().ok())))?;
    let from = s("data_prestito").map(String::from).unwrap_or_else(today);
    let due = s("data_scadenza");
    if !is_date(&from) || due.is_some_and(|d| !is_date(d)) {
        return Err(bad("Data non valida.", "data_prestito"));
    }
    if due.is_some_and(|d| *d < *from) {
        return Err(bad("La data di rientro precede quella del prestito.", "data_scadenza"));
    }
    let person = match &known { Some(p) => p["id"].as_i64().unwrap_or(0), None => crate::people::named(c, who)? };
    crate::people::reach(c, person, s("contatto"))?;
    c.execute("INSERT INTO main.prestiti (libro_id, copia_id, persona_id, persona, contatto, data_prestito, data_scadenza, note, stato_uscita, lettore_id) VALUES (?,?,?,?,?,?,?,?,?,?)", params![book, copy, person, who, s("contatto"), from, due, s("note"), s("stato_uscita"), crate::readers::id()])?;
    let id = c.last_insert_rowid();
    // who was waiting for it waits no more
    c.execute("UPDATE main.prenotazioni SET prestito_id = ? WHERE libro_id = ? AND persona_id = ? AND prestito_id IS NULL", [id, book, person])?;
    Ok(id)
}

pub fn give_back(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let (from, back): (String, Option<String>) = c.query_row("SELECT data_prestito, data_restituzione FROM prestiti WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if back.is_some() {
        return Err(Error::new(409, "Il prestito è già chiuso."));
    }
    let d = b["data"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| today().max(from.clone()));
    if !is_date(&d) || d < from {
        return Err(bad("Data non valida.", "data"));
    }
    let s = |k: &str| b[k].as_str().map(text::trim).filter(|s| !s.is_empty());
    c.execute("UPDATE main.prestiti SET data_restituzione = ?, stato_rientro = ?, nota_rientro = ?, chiuso_il = datetime('now') WHERE id = ?", params![d, s("stato_rientro"), s("nota_rientro"), id])?;
    Ok(())
}

/// Changes a loan. Once it is closed, only what is written about it.
pub fn loan_edit(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let mut old = crate::diary::one(c, "prestiti", id)?;
    if let Some(p) = old["persona_id"].as_i64() { old["persona"] = crate::people::get(c, p)?["nome"].clone(); }
    let s = |k: &str| b[k].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from);
    let now = |k: &str| if b.get(k).is_some() { s(k) } else { old[k].as_str().map(String::from) };
    let closed = !old["data_restituzione"].is_null();
    if closed && ["persona", "data_prestito", "data_scadenza"].iter().any(|k| b.get(*k).is_some() && now(k).as_deref() != old[*k].as_str()) {
        return Err(Error::new(409, "Il prestito è già chiuso."));
    }
    let who = now("persona").ok_or_else(|| bad("Scrivi a chi presti il libro.", "persona"))?;
    let (from, due) = (now("data_prestito").unwrap_or_default(), now("data_scadenza"));
    for (k, d) in [("data_prestito", Some(&from)), ("data_scadenza", due.as_ref())] {
        if d.is_some_and(|d| !is_date(d)) { return Err(bad("Data non valida.", k)); }
    }
    if due.as_ref().is_some_and(|d| *d < from) {
        return Err(bad("La data di rientro precede quella del prestito.", "data_scadenza"));
    }
    if let Some(k) = b["copia_id"].as_i64().or_else(|| s("copia_id").and_then(|s| s.parse().ok())).filter(|k| !closed && old["copia_id"] != *k) {
        let copy = crate::exemplars::free(c, old["libro_id"].as_i64().unwrap_or(0), Some(k))?;
        c.execute("UPDATE main.prestiti SET copia_id = ? WHERE id = ?", [copy, id])?;
    }
    // another name is another person; the same one written in another way is not
    let same = old["persona"].as_str().is_some_and(|o| crate::people::key(o) == crate::people::key(&who));
    if let (Some(a), Some(z)) = (old["data_scadenza"].as_str(), due.as_deref()) { if z > a { crate::loans::noted(c, id, Some(a), z)?; } }
    let person = match old["persona_id"].as_i64() { p if same && (closed || p.is_some()) => p, _ => Some(crate::people::named(c, &who)?) };
    if let Some(p) = person { crate::people::reach(c, p, s("contatto").as_deref())?; }
    c.execute("UPDATE main.prestiti SET persona_id = ?, persona = ?, contatto = ?, data_prestito = ?, data_scadenza = ?, note = ?, stato_uscita = ?, stato_rientro = ?, nota_rientro = ? WHERE id = ?",
        params![person, who, now("contatto"), from, due, now("note"), now("stato_uscita"), now("stato_rientro"), now("nota_rientro"), id])?;
    Ok(())
}

// ---- people, publishers, series, shelves, genres ---------------------------

/// (table, editable columns, column of the count join)
fn entity(kind: &str) -> Res<(&'static str, &'static [&'static str], &'static str)> {
    Ok(match kind {
        "authors" => ("autori", &["nome", "pseudonimo", "data_nascita", "data_morte", "nazionalita", "biografia", "sito_web", "wikidata", "biografia_fonte", "biografia_licenza", "ritratto", "ritratto_fonte", "ritratto_licenza", "ritratto_autore"], "SELECT count(DISTINCT j.libro_id) FROM libri_autori j JOIN libri l ON l.id = j.libro_id WHERE j.autore_id = t.id AND l.deleted_at IS NULL"),
        "publishers" => ("editori", &["nome", "sito_web", "note", "indirizzo", "telefono", "email", "referente_nome", "referente_telefono", "referente_email", "codice_fiscale"], "SELECT count(*) FROM libri_editori j JOIN libri l ON l.id = j.libro_id WHERE j.editore_id = t.id AND l.deleted_at IS NULL"),
        "series" => ("collane", &["nome", "descrizione", "tipo", "parent_id", "volumi", "indice_volumi", "ordine", "gruppo", "ciclo", "ordine_ciclo", "conclusa"], "SELECT count(*) FROM libri l WHERE l.deleted_at IS NULL AND l.id IN (WITH RECURSIVE s(id) AS (SELECT t.id UNION SELECT g.id FROM collane g JOIN s ON g.parent_id = s.id) SELECT x.id FROM libri x JOIN s ON s.id = x.collana_id UNION SELECT j.libro_id FROM libri_collane j JOIN s ON s.id = j.collana_id)"),
        "shelves" => ("posizioni", &[], "SELECT count(*) FROM libri l WHERE l.deleted_at IS NULL AND l.id IN (WITH RECURSIVE s(id) AS (SELECT t.id UNION SELECT g.id FROM posizioni g JOIN s ON g.parent_id = s.id) SELECT x.id FROM libri x JOIN s ON s.id = x.posizione_id UNION SELECT k.libro_id FROM copie k JOIN s ON s.id = k.posizione_id)"),
        "genres" => ("generi", &["nome", "parent_id"], "WITH RECURSIVE sotto(id) AS (SELECT t.id UNION SELECT g.id FROM generi g JOIN sotto ON g.parent_id = sotto.id) SELECT count(*) FROM libri l WHERE l.genere_id IN (SELECT id FROM sotto) AND l.deleted_at IS NULL"),
        _ => return Err(Error::new(404, "Elemento non trovato.")),
    })
}

/// The first series of an item is in the item: with none there, another takes its place.
fn first_series(c: &Connection, id: i64) -> Res<()> {
    c.execute("DELETE FROM main.libri_collane WHERE libro_id = ?1 AND collana_id = (SELECT collana_id FROM libri WHERE id = ?1)", [id])?;
    if c.execute("UPDATE main.libri SET (collana_id, numero_serie) = (SELECT collana_id, numero_serie FROM libri_collane WHERE libro_id = ?1 ORDER BY collana_id LIMIT 1) WHERE id = ?1 AND collana_id IS NULL AND EXISTS (SELECT 1 FROM libri_collane WHERE libro_id = ?1)", [id])? > 0 {
        c.execute("DELETE FROM main.libri_collane WHERE libro_id = ?1 AND collana_id = (SELECT collana_id FROM libri WHERE id = ?1)", [id])?;
    }
    Ok(())
}

fn books_of(kind: &str) -> &'static str {
    match kind {
        "authors" => "SELECT DISTINCT libro_id FROM libri_autori WHERE autore_id = ?",
        "publishers" => "SELECT libro_id FROM libri_editori WHERE editore_id = ?",
        "series" => "SELECT id FROM libri WHERE collana_id = ?1 UNION SELECT libro_id FROM libri_collane WHERE collana_id = ?1",
        "shelves" => "SELECT id FROM libri WHERE posizione_id = ?",
        _ => "SELECT id FROM libri WHERE genere_id = ?",
    }
}

/// The same count without the wishes: what a click on the name then shows.
fn at_home(count: &str) -> String { count.replace("l.deleted_at IS NULL", "l.deleted_at IS NULL AND l.is_desiderata = 0") }
/// What each person did, and on how many items: a translator is not an author.
fn roles_of(c: &Connection, id: Option<i64>) -> Res<std::collections::HashMap<i64, Value>> {
    let mut out = std::collections::HashMap::<i64, Value>::new();
    for x in rows(c, "SELECT j.autore_id AS di, j.ruolo AS ruolo, count(*) AS n FROM libri_autori j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL AND (?1 IS NULL OR j.autore_id = ?1) GROUP BY 1, 2", &[id.map(Sql::Integer).unwrap_or(Sql::Null)])? {
        if let (Some(di), Some(r)) = (x["di"].as_i64(), x["ruolo"].as_str()) { out.entry(di).or_insert(json!({}))[r] = x["n"].clone(); }
    }
    Ok(out)
}

/// The three items that stand for an author or a publisher in the lists: at home and with a cover first, then the last arrived.
fn works_of(c: &Connection, kind: &str) -> Res<std::collections::HashMap<i64, Vec<Value>>> {
    let (t, k) = match kind { "authors" => ("libri_autori", "autore_id"), "publishers" => ("libri_editori", "editore_id"),
        // the main genres, with what is under them
        "genres" => ("(WITH RECURSIVE s(di, id) AS (SELECT id, id FROM generi WHERE parent_id IS NULL UNION SELECT s.di, g.id FROM generi g JOIN s ON g.parent_id = s.id) SELECT s.di, x.id AS libro_id FROM libri x JOIN s ON s.id = x.genere_id)", "di"), _ => return Ok(Default::default()) };
    let mut out = std::collections::HashMap::<i64, Vec<Value>>::new();
    for mut x in rows(c, &format!("SELECT * FROM (SELECT j.di, l.id, l.titolo, l.copertina, l.tipo_media, row_number() OVER (PARTITION BY j.di ORDER BY l.is_desiderata, l.copertina IS NULL, l.id DESC) AS n FROM (SELECT DISTINCT {k} AS di, libro_id FROM {t}) j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL) WHERE n <= 3 ORDER BY di, n"), &[])? {
        let Some(di) = x["di"].as_i64() else { continue };
        let o = x.as_object_mut().unwrap();
        o.remove("di"); o.remove("n");
        out.entry(di).or_default().push(x);
    }
    Ok(out)
}

/// What `entity` counts beside one name, for all the names in one reading: every item `w` finds, and the ones at home.
/// In a tree an item counts once where it stands and once in each place above, however many of its copies are there.
fn counted(c: &Connection, kind: &str, w: &str, p: &[Sql]) -> Res<std::collections::HashMap<i64, (i64, i64)>> {
    let (tree, members) = match kind {
        "authors" => ("", "SELECT libro_id, autore_id AS di FROM libri_autori"),
        "publishers" => ("", "SELECT libro_id, editore_id AS di FROM libri_editori"),
        "series" => ("collane", "SELECT id AS libro_id, collana_id AS di FROM libri WHERE collana_id IS NOT NULL UNION ALL SELECT libro_id, collana_id FROM libri_collane"),
        "shelves" => ("posizioni", "SELECT id AS libro_id, posizione_id AS di FROM libri WHERE posizione_id IS NOT NULL UNION ALL SELECT libro_id, posizione_id FROM copie WHERE posizione_id IS NOT NULL"),
        _ => ("generi", "SELECT id AS libro_id, genere_id AS di FROM libri WHERE genere_id IS NOT NULL"),
    };
    let mut up = std::collections::HashMap::<i64, i64>::new();
    if !tree.is_empty() { for x in c.prepare(&format!("SELECT id, parent_id FROM {tree} WHERE parent_id IS NOT NULL"))?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? { let (i, p) = x?; up.insert(i, p); } }
    let mut of = std::collections::HashMap::<i64, Vec<(i64, bool)>>::new();
    let mut st = c.prepare(&format!("SELECT j.di, l.id, l.is_desiderata = 0 FROM ({members}) j JOIN libri l ON l.id = j.libro_id {w}"))?;
    let mut all = st.query(params_from_iter(p))?;
    while let Some(r) = all.next()? {
        let (mut at, book): (i64, (i64, bool)) = (r.get(0)?, (r.get(1)?, r.get::<_, Option<bool>>(2)?.unwrap_or(false)));
        let mut seen = vec![];
        loop {
            of.entry(at).or_default().push(book);
            seen.push(at);
            match up.get(&at) { Some(p) if !seen.contains(p) => at = *p, _ => break }
        }
    }
    Ok(of.into_iter().map(|(i, mut l)| { l.sort_unstable(); l.dedup(); (i, (l.len() as i64, l.iter().filter(|b| b.1).count() as i64)) }).collect())
}

/// `by_name`: for suggestions, where a nationality or an address would be noise.
pub fn entities(c: &Connection, kind: &str, q: &str, by_name: bool) -> Res<Value> {
    let (t, _, _) = entity(kind)?;
    let key = if kind == "shelves" { "percorso" } else if kind == "authors" { if by_name { "nome || ' ' || coalesce(pseudonimo, '')" } else { "nome || ' ' || coalesce(pseudonimo, '') || ' ' || coalesce(nazionalita, '') || ' ' || coalesce(sito_web, '')" } } else if kind == "publishers" && !by_name { "nome || ' ' || coalesce(sito_web, '')" } else { "nome" };
    let mut v = rows(c, &format!("SELECT t.*, {key} AS _k, 0 AS libri, 0 AS in_casa FROM {t} t"), &[])?;
    let terms = search::terms(q);
    v.retain(|x| { let k = x["_k"].as_str().unwrap_or(""); search::matches(k, &text::fold(k), &terms) });
    let counts = counted(c, kind, "WHERE l.deleted_at IS NULL", &[])?;
    for x in &mut v { let n = x["id"].as_i64().and_then(|i| counts.get(&i)).copied().unwrap_or_default(); x["libri"] = json!(n.0); x["in_casa"] = json!(n.1); }
    let danish = crate::db::setting(c, "lingua")?.as_deref() == Some("da");
    let sort = |x: &Value| { let k = x[if kind == "shelves" { "_k" } else { "nome" }].as_str().unwrap_or("").to_string(); text::sort_key(&if kind == "authors" { names::invert(&k) } else { k }, danish) };
    v.sort_by_cached_key(sort);
    if kind == "shelves" { let at: std::collections::HashMap<i64, usize> = crate::places::order(c)?.into_iter().enumerate().map(|(n, i)| (i, n)).collect(); v.sort_by_key(|x| at.get(&x["id"].as_i64().unwrap_or(0)).copied()); v.iter_mut().for_each(crate::places::bare); }
    let mut parts = if kind == "authors" && !by_name { roles_of(c, None)? } else { Default::default() };
    let mut works = if by_name { Default::default() } else { works_of(c, kind)? };
    for x in &mut v {
        if let Some(l) = x["id"].as_i64().and_then(|i| works.remove(&i)) { x["opere"] = json!(l); }
        if let Some(r) = x["id"].as_i64().and_then(|i| parts.remove(&i)) { x["ruoli"] = r; }
        // the letter a name is filed under, which for a person is the one of the surname
        if ["authors", "publishers"].contains(&kind) && !by_name {
            let n = x["nome"].as_str().unwrap_or("").to_string();
            let n = if kind == "authors" { names::invert(&n) } else { n };
            let own = n.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            let plain = if danish && ["Æ", "Ø", "Å"].contains(&own.as_str()) { own } else { text::fold(&own).chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default() };
            x["iniziale"] = json!(if plain.chars().all(char::is_alphabetic) && !plain.is_empty() { plain } else { "#".into() });
        }
        x.as_object_mut().unwrap().remove("_k");
    }
    Ok(json!({ "items": v }))
}

pub fn entity_get(c: &Connection, kind: &str, id: i64) -> Res<Value> {
    let (t, _, count) = entity(kind)?;
    let mut x = c.query_row(&format!("SELECT t.*, ({count}) AS libri, ({}) AS in_casa FROM {t} t WHERE id = ?", at_home(count)), [id], row_json)?;
    if kind == "authors" { x["ruoli"] = roles_of(c, Some(id))?.remove(&id).unwrap_or(json!({})); }
    if kind == "shelves" { crate::places::bare(&mut x); }
    Ok(x)
}

fn genre_depth(c: &Connection, id: i64) -> Res<i64> {
    Ok(c.query_row("WITH RECURSIVE t(id, n) AS (SELECT ?, 1 UNION ALL SELECT g.parent_id, n + 1 FROM generi g JOIN t ON g.id = t.id WHERE g.parent_id IS NOT NULL AND n < 50) SELECT max(n) FROM t", [id], |r| r.get(0))?)
}
fn genre_height(c: &Connection, id: i64) -> Res<i64> {
    Ok(c.query_row("WITH RECURSIVE t(id, n) AS (SELECT ?, 1 UNION ALL SELECT g.id, n + 1 FROM generi g JOIN t ON g.parent_id = t.id WHERE n < 50) SELECT max(n) FROM t", [id], |r| r.get(0))?)
}

pub fn entity_save(c: &Connection, kind: &str, id: Option<i64>, b: &Value) -> Res<i64> {
    if kind == "shelves" { return crate::places::save(c, id, b); }
    if kind == "series" && (b.get("indice_volumi").is_some() || b.get("volumi").is_some()) {
        let old = id.map(|id| entity_get(c, kind, id)).transpose()?.unwrap_or(Value::Null);
        let index = b.get("indice_volumi").unwrap_or(&old["indice_volumi"]);
        let total = b.get("volumi").unwrap_or(&old["volumi"]);
        if !index.is_null() {
            let list = crate::collections::reference(index.as_str().ok_or_else(|| bad("Valore non valido.", "indice_volumi"))?)?;
            let total = total.as_i64().or_else(|| total.as_str()?.trim().parse().ok());
            if total.is_some_and(|max| list.keys().any(|n| *n > max)) { return Err(bad("L’indice supera il totale dei volumi.", "indice_volumi")); }
        }
    }
    let (t, cols, _) = entity(kind)?;
    if let Some(i) = id { entity_get(c, kind, i)?; }
    let main = "nome";
    if (id.is_none() || b.get(main).is_some()) && b[main].as_str().map(text::trim).unwrap_or("").is_empty() {
        return Err(bad("Il nome è obbligatorio.", main));
    }
    let (mut k, mut v): (Vec<&str>, Vec<Sql>) = (vec![], vec![]);
    for col in cols {
        let Some(x) = b.get(*col) else { continue };
        let x = match x {
            Value::String(s) if *col == "nome" && kind == "authors" => Sql::Text(names::unquoted(s)),
            Value::String(s) if ["genere_id", "ordine", "parent_id", "volumi", "ordine_ciclo", "conclusa"].contains(col) => s.trim().parse().map(Sql::Integer).unwrap_or(if ["ordine", "conclusa"].contains(col) { Sql::Integer(0) } else { Sql::Null }),
            Value::String(s) if *col == "nome" => Sql::Text(text::collapse(s)),
            Value::String(s) if text::trim(s).is_empty() => Sql::Null,
            Value::String(s) if ["sito_web", "biografia_fonte", "ritratto_fonte"].contains(col) && !(s.starts_with("https://") || s.starts_with("http://")) => return Err(bad("L'indirizzo deve iniziare con http:// o https://", col)),
            Value::String(s) if *col == "wikidata" && !crate::authors::is_id(s) || *col == "ritratto" && !(crate::exchange::safe_name(s) && s.starts_with(&format!("r{}-", id.unwrap_or(0)))) => return Err(bad("Valore non valido.", col)),
            Value::String(s) => Sql::Text(text::trim(s).into()),
            Value::Number(n) => n.as_i64().map(Sql::Integer).unwrap_or(Sql::Null),
            _ => Sql::Null,
        };
        k.push(col);
        v.push(x);
    }
    if kind == "authors" {
        // a text or a picture that is taken away takes with it where it came from
        for part in ["biografia", "ritratto"] {
            if k.iter().position(|x| *x == part).is_some_and(|i| v[i] == Sql::Null) {
                for col in cols.iter().filter(|x| x.starts_with(&format!("{part}_"))) {
                    match k.iter().position(|x| x == col) { Some(i) => v[i] = Sql::Null, None => { k.push(col); v.push(Sql::Null); } }
                }
            }
        }
        let old = id.map(|i| entity_get(c, kind, i)).transpose()?;
        let day = |f: &str| b.get(f).or(old.as_ref().map(|o| &o[f])).and_then(|v| v.as_str()).map(text::trim).filter(|s| !s.is_empty()).map(String::from);
        if let (Some(a), Some(z)) = (day("data_nascita"), day("data_morte")) {
            if z < a { return Err(bad("La morte precede la nascita.", "data_morte")); }
        }
        if let Some(Sql::Text(n)) = k.iter().position(|x| *x == "nome").map(|i| v[i].clone()) {
            let low = n.to_lowercase();
            let twin = rows(c, "SELECT id, nome FROM autori WHERE chiave = ?", &[Sql::Text(author_key(&n))])?.iter().any(|a| a["id"].as_i64() != id && a["nome"].as_str().unwrap_or("").to_lowercase() == low);
            if twin { return Err(Error::new(409, "Esiste già un elemento con questo nome.")); }
            k.push("chiave");
            v.push(Sql::Text(author_key(&n)));
        }
    }
    if kind == "genres" {
        let name = b["nome"].as_str().map(text::collapse);
        let parent = match (b.get("parent_id"), id) {
            (Some(p), _) => p.as_i64(),
            (None, Some(i)) => c.query_row("SELECT parent_id FROM generi WHERE id = ?", [i], |r| r.get(0))?,
            _ => None,
        };
        if let Some(p) = parent {
            entity_get(c, kind, p).map_err(|_| bad("Genere superiore non trovato.", "parent_id"))?;
            if let Some(i) = id {
                let inside: i64 = c.query_row("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM generi g JOIN t ON g.parent_id = t.id) SELECT count(*) FROM t WHERE id = ?2", [i, p], |r| r.get(0))?;
                if inside > 0 { return Err(bad("Un genere non può stare dentro sé stesso.", "parent_id")); }
            }
            if genre_depth(c, p)? + id.map(|i| genre_height(c, i)).transpose()?.unwrap_or(1) > 3 {
                return Err(bad("I generi hanno al massimo tre livelli.", "parent_id"));
            }
        }
        if let Some(n) = name {
            let twin = rows(c, "SELECT id, nome FROM generi WHERE parent_id IS ? AND id <> ?", &[parent.map(Sql::Integer).unwrap_or(Sql::Null), Sql::Integer(id.unwrap_or(0))])?;
            if twin.iter().any(|x| x["nome"].as_str().unwrap_or("").to_lowercase() == n.to_lowercase()) {
                return Err(Error::new(409, "Esiste già un elemento con questo nome."));
            }
        }
    } else if kind == "publishers" || kind == "series" {
        if kind == "series" {
            let at = |n: &str| k.iter().position(|x| *x == n);
            if let Some(i) = at("tipo") {
                if v[i] == Sql::Null { v[i] = Sql::Text("collana".into()); }
                if !matches!(&v[i], Sql::Text(t) if SERIES.contains(&t.as_str())) { return Err(bad("Valore non valido.", "tipo")); }
            }
            if let Some(Sql::Integer(n)) = at("volumi").map(|i| &v[i]) { if !(1..=9999).contains(n) { return Err(bad("Valore non valido.", "volumi")); } }
            if let Some(Sql::Integer(n)) = at("ordine_ciclo").map(|i| &v[i]) { if !(0..=65535).contains(n) { return Err(bad("Valore non valido.", "ordine_ciclo")); } }
            if let Some(i) = at("conclusa") { v[i] = Sql::Integer((v[i] == Sql::Integer(1)) as i64); }
            if let Some(i) = at("ordine") { if v[i] == Sql::Null { v[i] = Sql::Integer(0); } }
            if let Some(Sql::Integer(p)) = at("parent_id").map(|i| v[i].clone()) {
                entity_get(c, kind, p).map_err(|_| bad("Elemento non trovato.", "parent_id"))?;
                if let Some(i) = id { if under(c, i, p)? { return Err(bad("Una collana non può stare dentro sé stessa.", "parent_id")); } }
            }
        }
        if let Some(n) = b["nome"].as_str().map(text::collapse) {
            if let (Some(i), "series") = (id,kind) {
                c.execute("UPDATE main.collane SET indice_online = NULL WHERE id=? AND nome <> ? COLLATE NOCASE", params![i,n])?;
            }
            let twin = rows(c, &format!("SELECT id, nome FROM {t} WHERE id <> ?"), &[Sql::Integer(id.unwrap_or(0))])?;
            if let Some(x) = twin.iter().find(|x| x["nome"].as_str().unwrap_or("").to_lowercase() == n.to_lowercase()) {
                // renaming a series to the name of another one joins them, as on the web
                if let (Some(i), "series") = (id, kind) {
                    let keep = x["id"].as_i64().unwrap();
                    entity_merge(c, kind, keep, &[i])?;
                    return Ok(keep);
                }
                return Err(Error::new(409, "Esiste già un elemento con questo nome."));
            }
        }
    }
    let r = match id {
        None => c.execute(&format!("INSERT INTO main.{t} ({}) VALUES ({})", k.join(","), vec!["?"; k.len()].join(",")), params_from_iter(v)),
        Some(i) if k.is_empty() => return Ok(i),
        Some(i) => {
            v.push(Sql::Integer(i));
            c.execute(&format!("UPDATE main.{t} SET {} WHERE id = ?", k.iter().map(|x| format!("{x} = ?")).collect::<Vec<_>>().join(",")), params_from_iter(v))
        }
    };
    match r {
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => return Err(Error::new(409, "Esiste già un elemento con questo nome.")),
        r => r?,
    };
    let id = id.unwrap_or_else(|| c.last_insert_rowid());
    reindex_where(c, if kind == "genres" { "WITH RECURSIVE sotto(id) AS (SELECT ?1 UNION SELECT g.id FROM generi g JOIN sotto ON g.parent_id = sotto.id) SELECT id FROM libri WHERE genere_id IN (SELECT id FROM sotto)" } else { books_of(kind) }, id)?;
    crate::emeroteca::touched(c, kind, id)?;
    Ok(id)
}

pub fn entity_delete(c: &Connection, kind: &str, id: i64) -> Res<()> {
    let (t, _, _) = entity(kind)?;
    entity_get(c, kind, id)?;
    if kind == "shelves" { return crate::places::delete(c, id); }
    // A series is only a label: its books let it go. People, publishers and genres
    // in use are part of what the books say.
    let live: i64 = c.query_row(&format!("SELECT count(*) FROM libri WHERE deleted_at IS NULL AND id IN ({})", books_of(kind)), [id], |r| r.get(0))?;
    if live > 0 && kind != "series" {
        return Err(Error::new(409, "Ci sono libri collegati: spostali o unisci questa voce a un'altra.").with(json!({ "libri": live })));
    }
    if crate::emeroteca::used(c, kind, id)? > 0 { return Err(Error::new(409, "Voce collegata a testate o articoli dell’emeroteca: rimuovi i collegamenti o uniscila a un’altra.")); }
    if kind == "genres" && c.query_row("SELECT count(*) FROM generi WHERE parent_id = ?", [id], |r| r.get::<_, i64>(0))? > 0 {
        return Err(Error::new(409, "Il genere contiene sottogeneri: elimina o sposta prima quelli."));
    }
    let ids: Vec<i64> = c.prepare(books_of(kind))?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    // the number was of the series that goes: it does not stay for another one
    if kind == "series" { c.execute("UPDATE main.libri SET numero_serie = NULL WHERE collana_id = ?", [id])?; }
    c.execute(&format!("DELETE FROM main.{t} WHERE id = ?"), [id])?;
    ids.into_iter().try_for_each(|i| { if kind == "series" { first_series(c, i)?; } reindex(c, i) })
}

/// A genre with everything under it; what was in it stays, without a genre.
pub fn genre_uproot(c: &Connection, id: i64) -> Res<()> {
    entity_get(c, "genres", id)?;
    let below = "WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM generi g JOIN t ON g.parent_id = t.id)";
    let ids: Vec<i64> = c.prepare(&format!("{below} SELECT id FROM libri WHERE genere_id IN (SELECT id FROM t)"))?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    c.execute(&format!("{below} UPDATE main.libri SET genere_id = NULL WHERE genere_id IN (SELECT id FROM t)"), [id])?;
    c.execute(&format!("{below} UPDATE main.posizioni SET genere_id = NULL WHERE genere_id IN (SELECT id FROM t)"), [id])?;
    c.execute(&format!("{below} DELETE FROM main.generi WHERE id IN (SELECT id FROM t)"), [id])?;
    ids.into_iter().try_for_each(|i| reindex(c, i))
}

/// The genres Pinakes installs are the ones of literature. These are the others, group by group: names in the
/// languages of the program, the first one being the name of the group.
fn genre_more() -> Res<serde_json::Map<String, Value>> { Ok(serde_json::from_str(include_str!("../data/genres_more.json"))?) }
fn tongue(l: &str) -> usize { ["it", "en", "fr", "de", "da", "es", "ca", "ar", "zh"].iter().position(|x| *x == l).unwrap_or(1) }
fn genre_named(c: &Connection, name: &str, parent: Option<i64>) -> Res<Option<i64>> {
    let l = rows(c, "SELECT id, nome FROM generi WHERE parent_id IS ?", &[parent.map(Sql::Integer).unwrap_or(Sql::Null)])?;
    Ok(l.iter().find(|x| x["nome"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase()).and_then(|x| x["id"].as_i64()))
}
pub fn genre_groups(c: &Connection, locale: &str) -> Res<Value> {
    let n = tongue(locale);
    let mut v = vec![];
    for (k, l) in genre_more()? {
        let names: Vec<&str> = l.as_array().into_iter().flatten().filter_map(|x| x[n].as_str()).collect();
        let top = genre_named(c, names[0], None)?;
        let mut missing = 0;
        for x in &names[1..] { if top.is_none() || genre_named(c, x, top)?.is_none() { missing += 1; } }
        v.push(json!({ "id": k, "nome": names[0], "voci": names[1..], "mancano": missing }));
    }
    Ok(json!({ "items": v }))
}
/// Adds what is missing of the chosen groups and touches nothing of what is there.
pub fn genre_groups_add(c: &Connection, locale: &str, wanted: &[&str]) -> Res<i64> {
    let (n, all) = (tongue(locale), genre_more()?);
    let mut added = 0;
    for k in wanted {
        let l = all.get(*k).and_then(|l| l.as_array()).ok_or_else(|| bad("Valore non valido.", "gruppi"))?;
        let mut top = None;
        for x in l.iter().filter_map(|x| x[n].as_str()) {
            let id = match genre_named(c, x, top)? { Some(i) => i, None => { added += 1; entity_save(c, "genres", None, &json!({ "nome": x, "parent_id": top }))? } };
            if top.is_none() { top = Some(id); }
        }
    }
    Ok(added)
}

pub const SERIES: [&str; 9] = ["collana", "serie", "universo", "ciclo", "stagione", "spin_off", "arco", "opera", "altro"];
/// Whether the series `x` is `top` or stands somewhere inside it.
fn under(c: &Connection, top: i64, x: i64) -> Res<bool> {
    Ok(c.query_row("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM collane g JOIN t ON g.parent_id = t.id) SELECT EXISTS (SELECT 1 FROM t WHERE id = ?2)", [top, x], |r| r.get(0))?)
}

/// Moves everything from `others` onto `keep`, then removes them.
pub fn entity_merge(c: &Connection, kind: &str, keep: i64, others: &[i64]) -> Res<()> {
    let (t, cols, _) = entity(kind)?;
    entity_get(c, kind, keep)?;
    let others: Vec<i64> = others.iter().copied().filter(|o| *o != keep).collect();
    if others.is_empty() { return Err(Error::new(422, "Scegli almeno due elementi da unire.")); }
    for o in others {
        // already merged or deleted from another page
        if entity_get(c, kind, o).is_err_and(|e| e.status == 404) { continue; }
        match kind {
            "authors" => {
                c.execute("UPDATE OR IGNORE main.libri_autori SET autore_id = ? WHERE autore_id = ?", [keep, o])?;
                c.execute("UPDATE archivio_soggetti SET autore_id = ? WHERE autore_id = ?", [keep, o])?;
                // who was followed under the name that goes is followed under the one that stays
                c.execute("UPDATE OR IGNORE main.osservati SET autore_id = ? WHERE autore_id = ?", [keep, o])?;
                // principal and co-author of the same book collapse into principal
                c.execute("DELETE FROM main.libri_autori WHERE autore_id = ?1 AND ruolo = 'co-autore' AND libro_id IN (SELECT libro_id FROM libri_autori WHERE autore_id = ?1 AND ruolo = 'principale')", [keep])?;
            }
            "publishers" => {
                c.execute("UPDATE main.editori SET logo = (SELECT logo FROM editori WHERE id = ?) WHERE id = ? AND logo IS NULL", [o, keep])?;
                c.execute("UPDATE OR IGNORE main.libri_editori SET editore_id = ? WHERE editore_id = ?", [keep, o])?; }
            "series" => {
                c.execute("UPDATE main.collane SET indice_online = (SELECT indice_online FROM collane WHERE id=?) WHERE id=? AND indice_online IS NULL", [o,keep])?;
                c.execute("UPDATE main.libri SET collana_id = ? WHERE collana_id = ?", [keep, o])?;
                c.execute("UPDATE OR IGNORE main.libri_collane SET collana_id = ? WHERE collana_id = ?", [keep, o])?;
                c.execute("UPDATE OR IGNORE main.osservati SET collana_id = ? WHERE collana_id = ?", [keep, o])?;
                c.execute("DELETE FROM main.libri_collane WHERE collana_id = ?1 AND libro_id IN (SELECT id FROM libri WHERE collana_id = ?1)", [keep])?;
                // what stood in the one that goes stands in the one that stays, which never ends up inside itself
                let above: Option<i64> = c.query_row("SELECT parent_id FROM collane WHERE id = ?", [o], |r| r.get(0))?;
                if above.is_none_or(|a| !under(c, keep, a).unwrap_or(true)) { c.execute("UPDATE main.collane SET parent_id = ?1 WHERE id = ?2 AND (parent_id IS NULL OR parent_id = ?3)", params![above, keep, o])?; }
                c.execute("UPDATE main.collane SET parent_id = ?1 WHERE parent_id = ?2 AND id <> ?1", [keep, o])?;
            }
            "shelves" => { crate::places::merge(c, keep, o)?; continue; }
            _ => {
                let inside: i64 = c.query_row("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM generi g JOIN t ON g.parent_id = t.id) SELECT count(*) FROM t WHERE id = ?2", [o, keep], |r| r.get(0))?;
                if inside > 0 { return Err(Error::new(422, "Un genere non può essere unito a un suo sottogenere.")); }
                if genre_depth(c, keep)? + genre_height(c, o)? - 1 > 3 { return Err(Error::new(422, "I generi hanno al massimo tre livelli.")); }
                // same-named children are merged too, or the tree would hold twins
                let kids = rows(c, "SELECT a.id AS da, b.id AS a FROM generi a JOIN generi b ON lower(b.nome) = lower(a.nome) AND b.parent_id = ?1 WHERE a.parent_id = ?2", &[Sql::Integer(keep), Sql::Integer(o)])?;
                for k in kids { entity_merge(c, kind, k["a"].as_i64().unwrap(), &[k["da"].as_i64().unwrap()])?; }
                c.execute("UPDATE main.generi SET parent_id = ? WHERE parent_id = ?", [keep, o])?;
                c.execute("UPDATE main.libri SET genere_id = ? WHERE genere_id = ?", [keep, o])?;
                c.execute("UPDATE main.posizioni SET genere_id = ? WHERE genere_id = ?", [keep, o])?;
            }
        }
        // where a text or a picture came from goes with it, never to another one
        if kind == "authors" {
            for (part, more) in [("biografia", "biografia_fonte = NULL, biografia_licenza = NULL"), ("ritratto", "ritratto_fonte = NULL, ritratto_licenza = NULL, ritratto_autore = NULL")] {
                c.execute(&format!("UPDATE main.autori SET {more} WHERE id = ?1 AND (SELECT coalesce({part}, '') <> '' FROM autori WHERE id = ?2)"), [o, keep])?;
            }
        }
        crate::emeroteca::repoint(c, kind, keep, o)?;
        // what the kept record does not say is taken from the merged one
        if kind != "genres" {
            for col in cols.iter().filter(|x| !["nome", "tipo", "parent_id", "ordine"].contains(x)) {
                c.execute(&format!("UPDATE main.{t} SET {col} = coalesce(nullif({col}, ''), (SELECT {col} FROM {t} WHERE id = ?1)) WHERE id = ?2"), [o, keep])?;
            }
        }
        c.execute(&format!("DELETE FROM main.{t} WHERE id = ?"), [o])?;
    }
    reindex_where(c, books_of(kind), keep)?;
    crate::emeroteca::touched(c, kind, keep)
}

// ---- order on the shelves --------------------------------------------------

/// Numbers the books of a shelf 1, 2, 3… in the order given; the ones not named follow as they were.
pub fn arrange(c: &Connection, shelf: i64, ids: &[i64], by: &str) -> Res<()> {
    entity_get(c, "shelves", shelf)?;
    let order = match by {
        "autore" => "ordine_autore = '', ordine_autore, ordine_titolo, id",
        "titolo" => "ordine_titolo, id",
        "dewey" => "classificazione_dewey IS NULL, classificazione_dewey, ordine_autore, ordine_titolo, id",
        "anno" => "anno_pubblicazione IS NULL, anno_pubblicazione, ordine_titolo, id",
        _ => "posizione_progressiva IS NULL, posizione_progressiva, id",
    };
    let here: Vec<i64> = c.prepare(&format!("SELECT id FROM libri WHERE posizione_id = ? AND deleted_at IS NULL ORDER BY {order}"))?.query_map([shelf], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut all: Vec<i64> = vec![];
    for i in ids.iter().filter(|i| here.contains(i)).chain(&here) {
        if !all.contains(i) { all.push(*i) }
    }
    for (n, i) in all.iter().enumerate() {
        c.execute("UPDATE main.libri SET posizione_progressiva = ? WHERE id = ?", [n as i64 + 1, *i])?;
    }
    Ok(())
}

/// Where a book of this genre would go: the shelf set aside for it or for the genre above it,
/// else the one that already holds most of its kind.
pub fn suggest_shelf(c: &Connection, genre: i64) -> Res<Value> {
    let up = "WITH RECURSIVE t(id, n) AS (SELECT ?1, 0 UNION ALL SELECT g.parent_id, n + 1 FROM generi g JOIN t ON g.id = t.id WHERE g.parent_id IS NOT NULL AND n < 9)";
    let g = [Sql::Integer(genre)];
    let mut v = rows(c, &format!("{up} SELECT p.* FROM t JOIN posizioni p ON p.genere_id = t.id ORDER BY t.n, p.ordine, p.id LIMIT 1"), &g)?;
    if v.is_empty() {
        v = rows(c, &format!("{up} SELECT p.*, count(*) AS quanti FROM t JOIN libri l ON l.genere_id = t.id AND l.deleted_at IS NULL JOIN posizioni p ON p.id = l.posizione_id GROUP BY t.n, p.id ORDER BY t.n, quanti DESC, p.id LIMIT 1"), &g)?;
    }
    Ok(v.into_iter().next().unwrap_or(Value::Null))
}

// ---- figures ---------------------------------------------------------------

pub fn stats(c: &Connection, year: i32) -> Res<Value> {
    let one = |sql: &str| -> Res<Value> { Ok(c.query_row(sql, [], row_json)?) };
    let own = "FROM libri l WHERE l.deleted_at IS NULL AND l.is_desiderata = 0";
    let y = [Sql::Text(year.to_string())];
    Ok(json!({
        "totali": one(&format!("SELECT count(*) AS libri, coalesce(sum((SELECT count(*) FROM copie k WHERE k.libro_id = l.id AND k.stato <> 'persa')),0) AS copie, coalesce(sum(stato_lettura='letto'),0) AS letti, coalesce(sum(stato_lettura='in_lettura'),0) AS in_lettura, coalesce(sum(stato_lettura='da_leggere'),0) AS da_leggere, coalesce(sum(stato_lettura='abbandonato'),0) AS abbandonati, coalesce(sum(numero_pagine),0) AS pagine, coalesce(sum(CASE WHEN stato_lettura='letto' THEN numero_pagine END),0) AS pagine_lette, round(coalesce(sum((SELECT sum(coalesce(k.prezzo, l.value, l.prezzo)) FROM copie k WHERE k.libro_id = l.id AND k.stato <> 'persa')),0),2) AS valore, round(avg(rating),2) AS voto {own}"))?,
        "desiderata": one("SELECT count(*) AS n FROM libri WHERE deleted_at IS NULL AND is_desiderata = 1 AND desidera = 1")?["n"],
        "prestati": one("SELECT count(*) AS n FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL AND data_restituzione IS NULL")?["n"],
        "anno": year,
        "letti_mese": rows(c, "SELECT substr(x.fine,6,2) AS mese, count(*) AS n, coalesce(sum(l.numero_pagine),0) AS pagine FROM letture x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL AND x.abbandonata = 0 AND substr(x.fine,1,4) = ? GROUP BY 1 ORDER BY 1", &y)?,
        "letti_anno": rows(c, "SELECT substr(x.fine,1,4) AS anno, count(*) AS n FROM letture x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL AND x.abbandonata = 0 AND x.fine IS NOT NULL GROUP BY 1 ORDER BY 1", &[])?,
        "diario": rows(c, "SELECT x.id AS lettura, x.inizio, x.fine, x.voto, x.nota, l.id, l.titolo, l.tipo_media, l.copertina, l.numero_pagine, (SELECT a.nome FROM libri_autori la JOIN autori a ON a.id = la.autore_id WHERE la.libro_id = l.id ORDER BY la.ordine LIMIT 1) AS autore FROM letture x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL AND x.abbandonata = 0 AND substr(x.fine,1,4) = ? ORDER BY x.fine DESC, x.id DESC", &y)?,
        "obiettivo": crate::db::setting(c, &crate::readers::mine(c, &format!("obiettivo_{year}"))?)?.and_then(|s| s.parse::<i64>().ok()),
        "generi": rows(c, "WITH RECURSIVE t(id, root) AS (SELECT id, nome FROM generi WHERE parent_id IS NULL UNION ALL SELECT g.id, t.root FROM generi g JOIN t ON g.parent_id = t.id) SELECT t.root AS nome, count(*) AS n FROM libri l JOIN t ON t.id = l.genere_id WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 GROUP BY 1 ORDER BY n DESC, 1 LIMIT 12", &[])?,
        "tipi": rows(c, "SELECT tipo_media AS nome, count(*) AS n, coalesce(sum(durata_minuti),0) AS minuti FROM libri WHERE deleted_at IS NULL AND is_desiderata = 0 GROUP BY 1 ORDER BY n DESC, 1", &[])?,
        "autori": rows(c, "SELECT a.id, a.nome, count(DISTINCT l.id) AS n FROM libri_autori la JOIN autori a ON a.id = la.autore_id JOIN libri l ON l.id = la.libro_id WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 GROUP BY a.id HAVING max(la.ruolo = 'principale') ORDER BY n DESC, a.nome LIMIT 10", &[])?,
        "lingue": rows(c, "SELECT lingua AS nome, count(*) AS n FROM libri WHERE deleted_at IS NULL AND is_desiderata = 0 AND lingua <> '' GROUP BY 1 ORDER BY n DESC, 1 LIMIT 10", &[])?,
    }))
}

/// One filter of the catalogue: its choices and how many items each would give with the other filters as they
/// are. `nome` narrows a long list; at most sixty answer, the ones with more items first.
pub fn facet(c: &Connection, kind: &str, r: &Req) -> Res<Value> {
    let (what, join) = match kind {
        "autore" => ("a.id AS id, a.nome AS nome, a.pseudonimo AS pseudonimo, count(DISTINCT l.id) AS n", "JOIN libri_autori j ON j.libro_id = l.id JOIN autori a ON a.id = j.autore_id"),
        "editore" => ("e.id AS id, e.nome AS nome, count(*) AS n", "JOIN libri_editori j ON j.libro_id = l.id JOIN editori e ON e.id = j.editore_id"),
        "collana" => ("s.id AS id, s.nome AS nome, count(*) AS n", "JOIN (WITH RECURSIVE t(root, id) AS (SELECT id, id FROM collane UNION SELECT t.root, g.id FROM collane g JOIN t ON g.parent_id = t.id) SELECT DISTINCT t.root, m.libro_id FROM t JOIN (SELECT id AS libro_id, collana_id FROM libri WHERE collana_id IS NOT NULL UNION SELECT libro_id, collana_id FROM libri_collane) m ON m.collana_id = t.id) w ON w.libro_id = l.id JOIN collane s ON s.id = w.root"),
        "tag" => ("s.id AS id, s.nome AS nome, s.colore AS colore, count(*) AS n", "JOIN libri_tag w ON w.libro_id = l.id JOIN tag s ON s.id = w.tag_id"),
        "raccolta" => ("s.id AS id, s.nome AS nome, count(*) AS n", "JOIN raccolte_libri w ON w.libro_id = l.id JOIN raccolte s ON s.id = w.raccolta_id"),
        // a genre counts what is under it too, and says where it stands in the tree
        "genere" => ("t.root AS id, t.nome AS nome, t.sopra AS sopra, count(*) AS n", "JOIN (WITH RECURSIVE p(id, nome, sopra) AS (SELECT id, nome, '' FROM generi WHERE parent_id IS NULL UNION ALL SELECT g.id, g.nome, p.sopra || p.nome || ' › ' FROM generi g JOIN p ON g.parent_id = p.id), t(root, id) AS (SELECT id, id FROM generi UNION SELECT t.root, g.id FROM generi g JOIN t ON g.parent_id = t.id) SELECT t.root, t.id, p.nome, p.sopra FROM t JOIN p ON p.id = t.root) t ON t.id = l.genere_id"),
        _ => return Err(Error::new(404, "Elemento non trovato.")),
    };
    let mut q = r.query.clone();
    q.remove(kind);
    // the wishes have the same filters, on their own page
    q.entry("desiderata".into()).or_insert("0".into());
    let (w, p) = filter(c, &Req { method: String::new(), path: String::new(), query: q.clone(), body: vec![] })?;
    // who only translated or drew is not an author: found by writing the name, not offered among them
    let only = if kind == "autore" && r.q("nome").trim().is_empty() { "HAVING max(j.ruolo IN ('principale', 'co-autore'))" } else { "" };
    let mut v = rows(c, &format!("SELECT {what} FROM libri l {join} {w} GROUP BY 1 {only} ORDER BY n DESC, in_ordine(nome)"), &p)?;
    // the dynamic collections have no rows to join: each is counted by its rules, within the same filters
    if kind == "raccolta" { v.extend(crate::collections::counted(c, &q)?); v.sort_by_key(|x| std::cmp::Reverse(x["n"].as_i64())); }
    let terms = search::terms(r.q("nome"));
    v.retain(|x| { let k = ["sopra", "nome", "pseudonimo"].iter().filter_map(|f| x[*f].as_str()).collect::<Vec<_>>().join(" "); search::matches(&k, &text::fold(&k), &terms) });
    let total = v.len();
    v.truncate(60);
    Ok(json!({ "items": v, "total": total }))
}

/// The first page: how many items answer to the chosen filters, and how many each other choice would
/// give. A choice does not narrow its own list, so it can be changed for another one.
pub fn overview(c: &Connection, r: &Req) -> Res<Value> {
    let but = |skip: &[&str], wish: &str| -> Res<(String, Vec<Sql>)> {
        let mut q = r.query.clone();
        q.retain(|k, _| !skip.contains(&k.as_str()));
        q.insert("desiderata".into(), wish.into());
        filter(c, &Req { method: String::new(), path: String::new(), query: q, body: vec![] })
    };
    let group = |skip: &[&str], what: &str, join: &str, order: &str| -> Res<Vec<Value>> {
        let (w, p) = but(skip, "0")?;
        rows(c, &format!("SELECT {what}, count(*) AS n FROM libri l {join} {w} GROUP BY 1 ORDER BY {order}"), &p)
    };
    let (w, p) = but(&[], "0")?;
    let mut all = c.query_row(&format!("SELECT count(*) AS libri, coalesce(sum(preferito),0) AS preferiti, coalesce(sum(collana_id IS NOT NULL),0) AS in_collana, coalesce(sum(EXISTS (SELECT 1 FROM raccolte_libri x WHERE x.libro_id = l.id)),0) AS in_raccolta, coalesce(sum(EXISTS (SELECT 1 FROM libri_tag x WHERE x.libro_id = l.id)),0) AS con_tag, coalesce(sum(EXISTS (SELECT 1 FROM prestiti x WHERE x.libro_id = l.id AND x.data_restituzione IS NULL)),0) AS prestati, coalesce(sum({}),0) AS disponibili FROM libri l {w}", available()), params_from_iter(&p), row_json)?;
    // wishes follow the kind of item only: they have no shelf and nobody has read them
    let wishes: i64 = match r.q("media") {
        "" => c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL AND is_desiderata = 1 AND desidera = 1", [], |x| x.get(0))?,
        m => c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL AND is_desiderata = 1 AND desidera = 1 AND tipo_media = ?", [m], |x| x.get(0))?,
    };
    all["desiderata"] = json!(wishes);
    // a library whose collections are all dynamic has items in a collection too
    if all["in_raccolta"] == 0 { let mut q = r.query.clone(); q.insert("desiderata".into(), "0".into()); all["in_raccolta"] = json!(crate::collections::counted(c, &q)?.iter().filter_map(|x| x["n"].as_i64()).max().unwrap_or(0)); }
    if r.q("pubblici") == "1" { all["con_tag"] = json!(0); }
    // read and to read are two choices of one list: like the others, counted without the one made there
    let states = group(&["stato"], "l.stato_lettura AS id", "", "1")?;
    for (k, id) in [("letti", "letto"), ("da_leggere", "da_leggere")] { all[k] = states.iter().find(|x| x["id"] == id).map_or(json!(0), |x| x["n"].clone()); }
    let (w, p) = but(&["lingua"], "0")?;
    let mut tongues: std::collections::BTreeMap<String, i64> = Default::default();
    for l in rows(c, &format!("SELECT l.lingua AS nome, count(*) AS n FROM libri l {w} AND l.lingua <> '' GROUP BY 1"), &p)? {
        for one in l["nome"].as_str().unwrap_or("").split(", ") {
            *tongues.entry(one.into()).or_default() += l["n"].as_i64().unwrap_or(0);
        }
    }
    let mut tongues: Vec<Value> = tongues.into_iter().map(|(k, n)| json!({ "id": k, "nome": k, "n": n })).collect();
    tongues.sort_by_key(|x| -x["n"].as_i64().unwrap());
    let roots = "JOIN (WITH RECURSIVE t(id, root, nome) AS (SELECT id, id, nome FROM generi WHERE parent_id IS NULL UNION ALL SELECT g.id, t.root, t.nome FROM generi g JOIN t ON g.parent_id = t.id) SELECT * FROM t) t ON t.id = l.genere_id";
    // a room counts what is on its shelves too
    let (w, p) = but(&["posizione"], "0")?;
    let inside = counted(c, "shelves", &w, &p)?;
    let mut places = rows(c, "SELECT s.id AS id, s.parent_id AS parent_id, s.tipo AS tipo, s.nome AS nome, s.percorso AS percorso, s.stanza AS stanza, s.scaffale AS scaffale, s.mensola AS mensola FROM posizioni s ORDER BY 1", &[])?;
    places.retain_mut(|x| { let n = x["id"].as_i64().and_then(|i| inside.get(&i)).map_or(0, |n| n.0); x["n"] = json!(n); n > 0 });
    let at: std::collections::HashMap<i64, usize> = crate::places::order(c)?.into_iter().enumerate().map(|(n, i)| (i, n)).collect();
    places.sort_by_key(|x| at.get(&x["id"].as_i64().unwrap_or(0)).copied());
    Ok(json!({
        "totali": all,
        "tipi": group(&["media"], "l.tipo_media AS id", "", "2 DESC, 1")?,
        // every kind there is, whatever the filters: a choice never makes the others disappear
        "tipi_presenti": rows(c, "SELECT DISTINCT tipo_media AS id FROM libri WHERE deleted_at IS NULL AND is_desiderata = 0", &[])?.into_iter().map(|x| x["id"].clone()).collect::<Vec<_>>(),
        "stati": states,
        "generi": group(&["genere"], "t.root AS id, t.nome AS nome", roots, "3 DESC, in_ordine(t.nome)")?,
        "posizioni": places,
        "lingue": tongues,
        "epoche": group(&["anno_da", "anno_a"], "l.anno_pubblicazione / 10 * 10 AS id", "", "1 DESC")?.into_iter().filter(|x| x["id"].as_i64().is_some_and(|y| y > 0)).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{readers::{Who, OWNER}, App, Reply};

    /// Who does not see every item is told by the lists what the page of each name says: only the items they see are
    /// counted, in the places and the series these stand in, and what holds nothing they see is not there.
    #[test]
    fn the_lists_count_as_the_pages_for_who_sees_a_part() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::copy("tests/fixtures/library-schema-9.db", dir.path().join("biblioteca.db")).unwrap();
        let app = App::with(dir.path(), Box::new(crate::scrape::Recorded("tests/fixtures".into()))).unwrap();
        let ask = |who: Who, m: &str, p: &str, b: Value| match app.handle_as(who, Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) if s < 300 => v, _ => panic!("{m} {p}") };
        let lia = ask(OWNER, "POST", "/api/readers", json!({ "nome": "Lia", "livello": "guarda" }))["id"].as_i64().unwrap();
        // the only item of the box, one with a second copy on another shelf, one that stands in two series
        for b in [8, 13, 1] { ask(OWNER, "PUT", &format!("/api/books/{b}/hidden"), json!({ "lettori": [lia] })); }
        let part = Who { id: lia, limited: true, away: true };
        let mut seen = vec![];
        for who in [OWNER, part] {
            for kind in ["authors", "publishers", "series", "shelves", "genres"] {
                let all = ask(who, "GET", &format!("/api/{kind}"), Value::Null)["items"].clone();
                for x in all.as_array().unwrap() {
                    let one = ask(who, "GET", &format!("/api/{kind}/{}", x["id"]), Value::Null);
                    assert_eq!((&x["libri"], &x["in_casa"]), (&one["libri"], &one["in_casa"]), "{} {kind} {}", who.id, x["nome"]);
                }
                seen.push(all.as_array().unwrap().iter().map(|x| (x["id"].as_i64().unwrap(), x["libri"].as_i64().unwrap())).collect::<Vec<_>>());
            }
            for x in ask(who, "GET", "/api/series/tree?tutte=1", Value::Null)["items"].as_array().unwrap() {
                let one = ask(who, "GET", &format!("/api/series/{}/inside", x["id"]), Value::Null);
                for k in ["libri", "in_casa", "finiti", "numeri_stimati", "ultimo_numero", "mancano_n", "numeri", "presenti", "titoli_mancanti"] { assert_eq!(x[k], one[k], "{} {} {k}", who.id, x["nome"]); }
            }
        }
        // the house by the sea: three items for who keeps the library, one for Lia, and no box
        let (mine, hers) = (&seen[3], &seen[8]);
        assert_eq!((mine.iter().find(|x| x.0 == 4), mine.iter().find(|x| x.0 == 9), hers.iter().find(|x| x.0 == 4), hers.iter().find(|x| x.0 == 9)), (Some(&(4, 3)), Some(&(9, 1)), Some(&(4, 1)), None));
        // the series that had only the hidden item is gone, and the one around it counts one less
        let (mine, hers) = (&seen[2], &seen[7]);
        assert_eq!((mine.iter().find(|x| x.0 == 5), mine.iter().find(|x| x.0 == 2), hers.iter().find(|x| x.0 == 5), hers.iter().find(|x| x.0 == 2)), (Some(&(5, 1)), Some(&(2, 5)), None, Some(&(2, 4))));
    }
}
