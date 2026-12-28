//! Opening, versioning and backing up the library file.
use crate::{Error, Res};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

pub const VERSION: i64 = 10;

pub fn open(path: &Path) -> Res<Connection> {
    let broken = |d: String| Error::new(500, "La biblioteca è danneggiata.").with(serde_json::json!({ "danneggiata": true, "detail": d }));
    let c = Connection::open(path)?;
    let sound = c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0));
    match sound {
        Ok(s) if s == "ok" => {}
        Ok(s) => return Err(broken(s)),
        Err(e) if matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)) => return Err(broken(e.to_string())),
        Err(e) => return Err(e.into()),
    }
    c.pragma_update(None, "journal_mode", "WAL")?;
    let old = version(&c)?;
    if (1..VERSION).contains(&old) {
        // the file is about to change shape: as it was, it stays among the copies
        crate::copies::write(path.parent().unwrap_or(Path::new(".")), &c, "aggiornamento")?;
    }
    init(c)
}

/// An empty library that is nowhere on the disk.
pub fn blank() -> Res<Connection> { init(Connection::open_in_memory()?) }

fn version(c: &Connection) -> Res<i64> {
    Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// A backup being restored: it must already be a sound library, never a new one.
pub fn open_existing(path: &Path) -> Res<Connection> {
    let bad = || Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.");
    let c = Connection::open(path).map_err(|_| bad())?;
    let sound: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| bad())?;
    let v = version(&c).map_err(|_| bad())?;
    if sound != "ok" || v < 1 {
        return Err(bad());
    }
    // A crafted file could carry triggers, views or generated columns: only a schema of this program is taken,
    // the one of its own version first, then the one of today.
    if v < VERSION {
        let then = Connection::open_in_memory()?;
        then.execute_batch(OLD[v as usize - 1])?;
        if schema(&c)? != schema(&then)? { return Err(bad()); }
    }
    let c = init(c)?;
    if schema(&c)? != schema(&blank()?)? {
        return Err(bad());
    }
    Ok(c)
}

/// The tables of each version before this one, kept to recognise its files.
const OLD: [&str; VERSION as usize - 1] = [include_str!("../data/schema-1.sql"), include_str!("../data/schema-2.sql"), include_str!("../data/schema-3.sql"), include_str!("../data/schema-4.sql"), include_str!("../data/schema-5.sql"), include_str!("../data/schema-6.sql"), include_str!("../data/schema-7.sql"), include_str!("../data/schema-8.sql"), include_str!("../data/schema-9.sql")];

/// Brings a library of an older version to this one, all or nothing: every table is made again as in a new
/// library and takes the rows of the old one, so that an updated file and a new one cannot be told apart.
fn update(c: &Connection, from: i64) -> Res<()> {
    let texts = |c: &Connection, sql: &str| -> Res<Vec<String>> { Ok(c.prepare(sql)?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?) };
    let tables = "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'";
    // the references of the other tables must not follow a table that is being put aside
    c.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA legacy_alter_table = ON;")?;
    let tx = c.unchecked_transaction()?;
    let had = texts(&tx, tables)?;
    let last: Vec<(String, i64)> = tx.prepare("SELECT name, seq FROM sqlite_sequence")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for i in texts(&tx, "SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL")? { tx.execute_batch(&format!("DROP INDEX \"{i}\""))?; }
    for t in &had { tx.execute_batch(&format!("ALTER TABLE \"{t}\" RENAME TO \"prima_{t}\""))?; }
    tx.execute_batch(include_str!("schema.sql"))?;
    for t in texts(&tx, tables)?.iter().filter(|t| had.contains(t)) {
        // the places become a tree: their names alone would not say who stands inside whom
        if from < 7 && t == "posizioni" { crate::places::convert(&tx)?; continue; }
        let cols = |t: &str| texts(&tx, &format!("SELECT name FROM pragma_table_info('{t}')"));
        let before = cols(&format!("prima_{t}"))?;
        let both = cols(t)?.into_iter().filter(|x| before.contains(x)).collect::<Vec<_>>().join(", ");
        tx.execute_batch(&format!("INSERT INTO {t} ({both}) SELECT {both} FROM prima_{t}"))?;
    }
    for t in &had { tx.execute_batch(&format!("DROP TABLE \"prima_{t}\""))?; }
    // a number once used is never given to another item, not even one that is gone
    for (t, n) in last {
        tx.execute("DELETE FROM sqlite_sequence WHERE name = ?", [&t])?;
        tx.execute("INSERT INTO sqlite_sequence (name, seq) VALUES (?, ?)", rusqlite::params![t, n])?;
    }
    if from < 3 {
        // version 2 had the table but never wrote in it: the diary begins with the dates of each item
        tx.execute_batch("DELETE FROM letture; INSERT INTO letture (libro_id, inizio, fine, abbandonata, voto) SELECT id, date_started, CASE WHEN stato_lettura <> 'in_lettura' AND date_read >= coalesce(date_started, date_read) THEN date_read END, stato_lettura = 'abbandonato', rating FROM libri WHERE stato_lettura <> 'da_leggere' AND (date_started IS NOT NULL OR date_read IS NOT NULL) ORDER BY id")?;
    }
    if from < 5 {
        // until now the copies were only a number: each has its row, and whoever has one out has the first, the second...
        tx.execute_batch("INSERT INTO copie (libro_id, numero) WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) SELECT l.id, n.i FROM libri l JOIN n ON n.i <= l.copie_totali ORDER BY l.id, n.i;
            UPDATE prestiti SET copia_id = (SELECT k.id FROM copie k WHERE k.libro_id = prestiti.libro_id AND k.numero = (SELECT count(*) FROM prestiti p WHERE p.libro_id = prestiti.libro_id AND p.data_restituzione IS NULL AND p.id <= prestiti.id)) WHERE data_restituzione IS NULL;
            UPDATE prestiti SET copia_id = (SELECT k.id FROM copie k WHERE k.libro_id = prestiti.libro_id) WHERE data_restituzione IS NOT NULL AND (SELECT count(*) FROM copie k WHERE k.libro_id = prestiti.libro_id) = 1")?;
    }
    crate::types::seed(&tx)?;
    if from < 7 {
        // nobody wrote down when: today would be a lie
        tx.execute_batch("UPDATE prestiti SET created_at = NULL")?;
        crate::people::convert(&tx)?;
    }
    // which work each record is was never worked out
    if from < 10 { crate::works::fill(&tx)?; }
    tx.pragma_update(None, "user_version", VERSION)?;
    tx.commit()?;
    c.execute_batch("PRAGMA legacy_alter_table = OFF;")?;
    Ok(())
}

fn schema(c: &Connection) -> Res<Vec<String>> {
    let mut st = c.prepare("SELECT type || ' ' || name || ' ' || tbl_name || ' ' || replace(coalesce(sql, ''), char(13), '') FROM sqlite_master WHERE NOT (type = 'table' AND name IN ('sqlite_stat1', 'sqlite_stat4')) ORDER BY 1")?;
    let all = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(all)
}

fn init(c: Connection) -> Res<Connection> {
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    use rusqlite::functions::FunctionFlags as F;
    c.create_scalar_function("in_ordine", 1, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(x.get::<Option<String>>(0)?.map(|s| crate::text::sort_key(&s, false))))?;
    c.create_scalar_function("parola", 2, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(crate::search::begins_word(x.get_raw(0).as_str().unwrap_or(""), x.get_raw(1).as_str().unwrap_or(""))))?;
    c.create_scalar_function("piega", 1, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(crate::text::fold(x.get_raw(0).as_str().unwrap_or(""))))?;
    c.create_scalar_function("minuscole", 1, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(x.get_raw(0).as_str().unwrap_or("").to_lowercase()))?;
    c.create_scalar_function("eta", 1, F::SQLITE_UTF8 | F::SQLITE_DETERMINISTIC, |x| Ok(crate::readers::age(x.get_raw(0).as_str().unwrap_or(""))))?;
    let v = version(&c)?;
    if v > VERSION {
        return Err(Error::new(409, "Questa biblioteca è stata creata con una versione più recente di Pinakes Desktop. Aggiorna il programma."));
    }
    if v == 0 {
        let tables: i64 = c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
        if tables > 0 {
            return Err(Error::new(409, "Il file non è una biblioteca di Pinakes Desktop."));
        }
        let tx = c.unchecked_transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        crate::types::seed(&tx)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
    } else if v < VERSION {
        update(&c, v)?;
    }
    crate::readers::by_code(&c)?;
    c.pragma_update(None, "foreign_keys", true)?;
    Ok(c)
}

pub fn setting(c: &Connection, k: &str) -> Res<Option<String>> {
    Ok(c.query_row("SELECT valore FROM impostazioni WHERE chiave = ?", [k], |r| r.get(0)).optional()?)
}

pub fn set_setting(c: &Connection, k: &str, v: &str) -> Res<()> {
    c.execute("INSERT INTO impostazioni (chiave, valore) VALUES (?, ?) ON CONFLICT DO UPDATE SET valore = excluded.valore", [k, v])?;
    Ok(())
}

/// First run: the genre tree Pinakes installs, in the chosen language.
pub fn seed_genres(c: &Connection, locale: &str) -> Res<()> {
    if c.query_row("SELECT count(*) FROM generi", [], |r| r.get::<_, i64>(0))? > 0 {
        return Ok(());
    }
    let all: serde_json::Value = serde_json::from_str(include_str!("../data/genres.json"))?;
    c.pragma_update(None, "defer_foreign_keys", true)?;
    let mut st = c.prepare("INSERT INTO generi (id, nome, parent_id) VALUES (?, ?, ?)")?;
    for g in all.get(locale).or(all.get("en")).and_then(|v| v.as_array()).into_iter().flatten() {
        st.execute((g[0].as_i64(), g[1].as_str(), g[2].as_i64()))?;
    }
    Ok(())
}
