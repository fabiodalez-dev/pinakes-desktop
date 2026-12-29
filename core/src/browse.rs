//! Personal catalogue views and reading order. Requests contain actions, never a replacement of someone else's list.
use crate::{catalog, db, readers, text, Error, Res};
use rusqlite::{types::Value as Sql, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Default, Deserialize, Serialize)]
struct Choices {
    #[serde(default)]
    queue: Vec<i64>,
    #[serde(default)]
    paused: Vec<i64>,
    #[serde(default)]
    dismissed: Vec<i64>,
    #[serde(default)]
    views: Vec<(String, String)>,
}

/// Who wrote the item `l`, as its page says it: the pen name first. A comic without a first author has whoever else signed it.
const BY: &str = "coalesce(
        (SELECT group_concat(x.n, ', ') FROM (SELECT coalesce(nullif(au.pseudonimo, ''), au.nome) AS n FROM libri_autori la JOIN autori au ON au.id=la.autore_id
            WHERE la.libro_id=l.id AND la.ruolo='principale' ORDER BY la.ordine, au.id) x),
        (SELECT coalesce(nullif(au.pseudonimo, ''), au.nome) FROM libri_autori la JOIN autori au ON au.id=la.autore_id
            WHERE la.libro_id=l.id ORDER BY la.ordine, au.id LIMIT 1)) AS autore";

fn invalid() -> Error {
    Error::new(422, "Valore non valido.")
}

fn load(c: &Connection) -> Res<Choices> {
    let Some(s) = db::setting(c, &readers::mine(c, "consulta")?)? else {
        return Ok(Choices::default());
    };
    serde_json::from_str(&s).map_err(|_| invalid())
}

fn reading_list(c: &Connection, ids: &[i64], state: &str) -> Res<Vec<Value>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    catalog::rows(
        c,
        &format!("SELECT l.id, l.titolo, l.copertina, l.tipo_media, l.anno_pubblicazione, l.stato_lettura, {BY}
        FROM json_each(?1) q JOIN libri l ON l.id=q.value
        WHERE l.deleted_at IS NULL AND l.is_desiderata=0 AND l.stato_lettura=?2 ORDER BY q.key"),
        &[Sql::Text(json!(ids).to_string()), Sql::Text(state.into())],
    )
}

pub fn summary(c: &Connection) -> Res<Value> {
    let current = load(c)?;
    let totals = catalog::rows(c, "SELECT count(*) AS libri,
        count(*) FILTER (WHERE stato_lettura='in_lettura') AS lettura,
        count(*) FILTER (WHERE preferito=1) AS preferiti,
        count(DISTINCT genere_id) AS generi,
        (SELECT count(DISTINCT autore_id) FROM libri_autori a JOIN libri b ON b.id=a.libro_id WHERE b.deleted_at IS NULL AND b.is_desiderata=0) AS autori,
        (SELECT count(DISTINCT editore_id) FROM libri_editori e JOIN libri b ON b.id=e.libro_id WHERE b.deleted_at IS NULL AND b.is_desiderata=0) AS editori,
        (SELECT count(*) FROM raccolte) AS raccolte,
        (SELECT count(*) FROM collane) AS collane
        FROM libri WHERE deleted_at IS NULL AND is_desiderata=0", &[])?;
    Ok(
        json!({ "counts": totals[0], "paused": reading_list(c, &current.paused, "in_lettura")?, "views": current.views, "queue": reading_list(c, &current.queue, "da_leggere")? }),
    )
}

pub fn change(c: &Connection, b: &Value) -> Res<Value> {
    let mut current = load(c)?;
    let name = text::collapse(b["name"].as_str().unwrap_or(""));
    let query = b["query"].as_str().unwrap_or("");
    match b["action"].as_str().unwrap_or("") {
        "save" if !name.is_empty() && name.chars().count() <= 80 && query.len() <= 4096 => {
            if current
                .views
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case(&name))
            {
                return Err(Error::new(409, "Esiste già un elemento con questo nome."));
            }
            if current.views.len() >= 200 {
                return Err(invalid());
            }
            current.views.push((name, query.into()));
        }
        "forget" => current.views.retain(|(n, _)| n != &name),
        action @ ("pause" | "resume" | "hide" | "show") => {
            let id = b["id"].as_i64().ok_or_else(invalid)?;
            let (list, state) = if matches!(action, "pause" | "resume") {
                (&mut current.paused, "in_lettura")
            } else {
                (&mut current.dismissed, "da_leggere")
            };
            list.retain(|i| *i != id);
            if matches!(action, "pause" | "hide") {
                if reading_list(c, &[id], state)?.is_empty() || list.len() >= 5000 {
                    return Err(invalid());
                }
                list.push(id);
            }
        }
        action @ ("add" | "remove" | "up" | "down") => {
            let id = b["id"].as_i64().ok_or_else(invalid)?;
            let index = current.queue.iter().position(|v| *v == id);
            match (action, index) {
                ("add", None) => {
                    if reading_list(c, &[id], "da_leggere")?.is_empty()
                        || current.queue.len() >= 5000
                    {
                        return Err(invalid());
                    }
                    current.queue.push(id);
                }
                ("remove", Some(i)) => {
                    current.queue.remove(i);
                }
                ("up" | "down", Some(i)) => {
                    let visible = reading_list(c, &current.queue, "da_leggere")?;
                    let at = visible
                        .iter()
                        .position(|x| x["id"] == id)
                        .ok_or_else(invalid)?;
                    let adj = if action == "up" {
                        at.saturating_sub(1)
                    } else {
                        (at + 1).min(visible.len() - 1)
                    };
                    let j = current
                        .queue
                        .iter()
                        .position(|n| visible[adj]["id"] == *n)
                        .ok_or_else(invalid)?;
                    current.queue.swap(i, j);
                }
                _ => {}
            }
        }
        _ => return Err(invalid()),
    }
    db::set_setting(
        c,
        &readers::mine(c, "consulta")?,
        &json!(current).to_string(),
    )?;
    summary(c)
}

pub fn quotes(c: &Connection, q: &str, count_only: bool) -> Res<Value> {
    let source = "FROM appunti a JOIN libri l ON l.id=a.libro_id
        WHERE a.lettore_id IS ?1 AND a.citazione=1 AND l.deleted_at IS NULL
        AND (?2='' OR instr(piega(a.testo || ' ' || l.titolo || ' ' || coalesce(l.ordine_autore,'')), ?2)>0)";
    let params = [
        readers::id().map_or(Sql::Null, Sql::Integer),
        Sql::Text(text::fold(q.trim())),
    ];
    if count_only {
        let n: i64 = c.query_row(&format!("SELECT count(*) {source}"), rusqlite::params_from_iter(params), |row| row.get(0))?;
        return Ok(json!({ "total": n }));
    }
    let rows = catalog::rows(
        c,
        &format!("SELECT a.id, a.testo, a.pagina, a.quando, a.da_file, l.id AS libro_id, l.titolo, l.copertina, l.tipo_media, {BY}
        {source} ORDER BY a.quando DESC, a.id DESC"),
        &params,
    )?;
    Ok(json!({ "items": rows }))
}

/// A pause belongs to this reading only. Starting a queued item consumes its place.
pub(crate) fn leave_lists(c: &Connection, id: i64) -> Res<()> {
    let mut current = load(c)?;
    let mut changed = false;
    for list in [
        &mut current.queue,
        &mut current.paused,
        &mut current.dismissed,
    ] {
        let n = list.len();
        list.retain(|v| *v != id);
        changed |= n != list.len();
    }
    if changed {
        db::set_setting(
            c,
            &readers::mine(c, "consulta")?,
            &json!(current).to_string(),
        )?;
    }
    Ok(())
}

/// Where an item is in the lists of this reader, for who puts it back there.
pub(crate) fn places(c: &Connection, id: i64) -> Res<Value> {
    let current = load(c)?;
    let at = |l: &[i64]| l.iter().position(|v| *v == id);
    Ok(json!({ "queue": at(&current.queue), "paused": at(&current.paused), "dismissed": at(&current.dismissed) }))
}
pub(crate) fn put_back(c: &Connection, id: i64, places: &Value) -> Res<()> {
    leave_lists(c, id)?;
    let mut current = load(c)?;
    let mut changed = false;
    for (k, list) in [("queue", &mut current.queue), ("paused", &mut current.paused), ("dismissed", &mut current.dismissed)] {
        let Some(at) = places[k].as_u64() else { continue };
        list.insert((at as usize).min(list.len()), id);
        changed = true;
    }
    if changed { db::set_setting(c, &readers::mine(c, "consulta")?, &json!(current).to_string())?; }
    Ok(())
}

/// Only suggest available items from this reader's catalogue. Never call external services.
pub fn discover(c: &Connection) -> Res<Value> {
    let current = load(c)?;
    let sql = format!("SELECT l.id, l.titolo, l.copertina, l.tipo_media, {BY}, (SELECT nome FROM collane WHERE id=l.collana_id) AS collana, l.numero_serie,
            CASE WHEN l.collana_id IS NOT NULL AND CAST(l.numero_serie AS INTEGER)>1
            AND EXISTS (SELECT 1 FROM libri p WHERE p.collana_id=l.collana_id AND p.deleted_at IS NULL
                AND p.is_desiderata=0 AND p.stato_lettura='letto' AND CAST(p.numero_serie AS INTEGER)+1=CAST(l.numero_serie AS INTEGER))
            THEN 1 WHEN l.preferito=1 THEN 2 ELSE 3 END AS motivo
        FROM libri l WHERE l.deleted_at IS NULL AND l.stato_lettura='da_leggere' AND {}
        AND l.id NOT IN (SELECT value FROM json_each(?1)) AND l.id NOT IN (SELECT value FROM json_each(?2))
        ORDER BY motivo, l.id LIMIT 12", catalog::available());
    let items = catalog::rows(
        c,
        &sql,
        &[
            Sql::Text(json!(current.dismissed).to_string()),
            Sql::Text(json!(current.queue).to_string()),
        ],
    )?;
    Ok(json!({ "items": items, "hidden": reading_list(c, &current.dismissed, "da_leggere")? }))
}
