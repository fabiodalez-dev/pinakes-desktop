//! The kinds of items: the ones the program comes with, and those a person adds for stamps, magazines, tools.
use crate::{catalog::rows, media, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

/// The fields that belong to some kinds only. Every other field is there for all of them.
pub const SHOWS: [&str; 14] = ["isbn", "numero_pagine", "numero_catalogo", "paese", "durata_minuti", "interpreti", "tracce", "sottotitoli", "classificazione_eta", "codice_regione", "piattaforma", "giocatori", "personaggi", "arco"];
/// The drawings a kind can have: names of `icon` in the interface.
pub const ICONS: [&str; 24] = ["scatola", "libro", "libri", "disco", "film", "cuffie", "fumetto", "pad", "dado", "camera", "foto", "carte", "foglio", "file", "pila", "archivio", "mano", "cuore", "luogo", "telefono", "casa", "gente", "tag", "matita"];
const SHAPES: [&str; 3] = ["alta", "quadra", "larga"];
/// The codes of the kinds made at home begin so, and never meet one the program may have tomorrow.
const OWN: &str = "mio_";

type BuiltIn = (&'static str, &'static str, &'static str, &'static str, &'static [&'static str]);
/// Code, name, drawing, shape of the cover, fields.
const BUILT_IN: [BuiltIn; media::TYPES.len()] = [
    ("libro", "Libro", "libro", "alta", &["isbn", "numero_pagine"]),
    ("disco", "Disco", "disco", "quadra", &["numero_catalogo", "paese", "durata_minuti", "interpreti", "tracce"]),
    ("audiolibro", "Audiolibro", "cuffie", "alta", &["isbn", "numero_pagine", "numero_catalogo", "paese", "durata_minuti", "interpreti", "tracce"]),
    ("dvd", "Film", "film", "alta", &["numero_catalogo", "paese", "durata_minuti", "interpreti", "tracce", "sottotitoli", "classificazione_eta", "codice_regione"]),
    ("fumetto", "Fumetto", "fumetto", "alta", &["isbn", "numero_pagine", "arco", "personaggi"]),
    ("videogioco", "Videogioco", "pad", "alta", &["piattaforma", "giocatori", "durata_minuti", "classificazione_eta"]),
    ("gioco", "Gioco da tavolo", "dado", "quadra", &["giocatori", "durata_minuti", "classificazione_eta"]),
    ("altro", "Altro", "scatola", "alta", &["isbn", "numero_pagine"]),
];

/// The kinds of the program are in every library, new or brought here from an older version.
pub fn seed(c: &Connection) -> Res<()> {
    for (n, (code, name, icon, shape, shows)) in BUILT_IN.iter().enumerate() {
        c.execute("INSERT INTO tipi (codice, nome, icona, forma, mostra, ordine, di_serie) VALUES (?, ?, ?, ?, ?, ?, 1) ON CONFLICT DO UPDATE SET nome = excluded.nome, icona = excluded.icona, forma = excluded.forma, mostra = excluded.mostra, ordine = excluded.ordine, di_serie = 1",
            params![code, name, icon, shape, json!(shows).to_string(), n as i64])?;
    }
    Ok(())
}
/// A file made by others may lack a kind, or have an item of a kind that is not there.
pub fn mend(c: &Connection) -> Res<()> {
    seed(c)?;
    c.execute_batch("UPDATE libri SET tipo_media = 'altro' WHERE tipo_media NOT IN (SELECT codice FROM tipi); UPDATE campi SET tipo_media = NULL WHERE tipo_media NOT IN (SELECT codice FROM tipi)")?;
    Ok(())
}

fn missing() -> Error { Error::new(404, "Elemento non trovato.") }

pub fn list(c: &Connection) -> Res<Vec<Value>> {
    let mut v = rows(c, "SELECT codice, nome, icona, forma, mostra, di_serie, (SELECT count(*) FROM libri l WHERE l.tipo_media = t.codice AND l.deleted_at IS NULL) AS n FROM tipi t ORDER BY di_serie DESC, ordine, in_ordine(nome)", &[])?;
    for x in &mut v { x["mostra"] = x["mostra"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(json!([])); }
    Ok(v)
}

/// The kind somebody means: by its code, by the name it has here, or by one of the words other programs use.
pub fn find(c: &Connection, word: &str) -> Res<Option<String>> {
    let w = text::trim(word);
    if w.is_empty() { return Ok(None); }
    if let Some(k) = c.prepare_cached("SELECT codice FROM tipi WHERE codice = ?")?.query_row([w], |r| r.get(0)).optional()? { return Ok(Some(k)); }
    if let Some(k) = media::normalize(w) { return Ok(Some(k.into())); }
    Ok(c.prepare_cached("SELECT codice FROM tipi WHERE piega(nome) = ? ORDER BY di_serie DESC LIMIT 1")?.query_row([text::fold(&text::collapse(w))], |r| r.get(0)).optional()?)
}

/// Makes a kind (`code` = None) or changes one. Those of the program stay as they are.
pub fn save(c: &Connection, code: Option<&str>, b: &Value) -> Res<String> {
    let bad = |m: &str, f: &str| Error::new(422, m).with(json!({ "field": f }));
    let old = code.map(|k| list(c)?.into_iter().find(|t| t["codice"] == k).ok_or_else(missing)).transpose()?;
    if old.as_ref().is_some_and(|o| o["di_serie"] == 1) { return Err(Error::new(409, "I tipi del programma non si cambiano.")); }
    let was = |k: &str| old.as_ref().map(|o| &o[k]);
    let name = text::collapse(b.get("nome").or(was("nome")).and_then(Value::as_str).unwrap_or(""));
    if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
    if name.chars().count() > 60 { return Err(bad("Il nome può avere al massimo 60 caratteri.", "nome")); }
    // a word that already means a kind would make a file say one thing and be read as another
    if find(c, &name)?.is_some_and(|k| Some(k.as_str()) != code) { return Err(Error::new(409, "Esiste già un tipo con questo nome.").with(json!({ "field": "nome" }))); }
    let one = |k: &str, all: &[&'static str]| -> Res<&'static str> {
        let v = b.get(k).or(was(k)).and_then(Value::as_str).unwrap_or(all[0]);
        all.iter().copied().find(|x| *x == v).ok_or_else(|| bad("Valore non valido.", k))
    };
    let (icon, shape) = (one("icona", &ICONS)?, one("forma", &SHAPES)?);
    let wants: Vec<&str> = b.get("mostra").or(was("mostra")).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    let shows = json!(SHOWS.iter().filter(|s| wants.contains(s)).collect::<Vec<_>>()).to_string();
    let code = match code {
        Some(k) => k.to_string(),
        None => {
            if c.query_row("SELECT count(*) FROM tipi", [], |r| r.get::<_, i64>(0))? >= 200 { return Err(Error::new(409, "Ci sono già troppi tipi.")); }
            let plain: String = text::fold(&name).chars().map(|x| if x.is_ascii_alphanumeric() { x } else { '_' }).take(40).collect();
            let plain = format!("{OWN}{}", plain.trim_matches('_'));
            let taken = |k: &str| -> Res<bool> { Ok(c.query_row("SELECT EXISTS (SELECT 1 FROM tipi WHERE codice = ?)", [k], |r| r.get(0))?) };
            let mut k = plain.clone();
            let mut n = 1;
            while taken(&k)? { n += 1; k = format!("{plain}_{n}"); }
            k
        }
    };
    c.execute("INSERT INTO tipi (codice, nome, icona, forma, mostra) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET nome = excluded.nome, icona = excluded.icona, forma = excluded.forma, mostra = excluded.mostra", params![code, name, icon, shape, shows])?;
    Ok(code)
}

/// Takes a kind away. Its items, those in the bin too, first go to another one: without `to` a kind in use stays.
pub fn delete(c: &Connection, code: &str, to: &str) -> Res<()> {
    let one = list(c)?.into_iter().find(|t| t["codice"] == code).ok_or_else(missing)?;
    if one["di_serie"] == 1 { return Err(Error::new(409, "I tipi del programma non si cambiano.")); }
    let n: i64 = c.query_row("SELECT count(*) FROM libri WHERE tipo_media = ?", [code], |r| r.get(0))?;
    if n > 0 && to.is_empty() { return Err(Error::new(409, "Ci sono elementi di questo tipo, anche nel cestino: scegli dove metterli.").with(json!({ "n": n }))); }
    if !to.is_empty() {
        if to == code || rows(c, "SELECT codice FROM tipi WHERE codice = ?", &[Sql::Text(to.into())])?.is_empty() { return Err(Error::new(422, "Valore non valido.").with(json!({ "field": "sposta" }))); }
        c.execute("UPDATE libri SET tipo_media = ?, updated_at = datetime('now') WHERE tipo_media = ?", [to, code])?;
    }
    // what was written in the fields of this kind follows the items; a field nobody used goes with it
    c.execute("DELETE FROM campi WHERE tipo_media = ? AND NOT EXISTS (SELECT 1 FROM campi_valori v WHERE v.campo_id = campi.id)", [code])?;
    c.execute("UPDATE campi SET tipo_media = nullif(?, '') WHERE tipo_media = ?", [to, code])?;
    c.execute("DELETE FROM tipi WHERE codice = ?", [code])?;
    Ok(())
}
