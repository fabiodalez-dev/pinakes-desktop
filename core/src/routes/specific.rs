//! Conservative enrichment for existing records. No cover replacement, guesses,
//! personal fields or overwriting data entered during the network request.
use super::tx;
use crate::{catalog, db, readers, App, Error, Res};
use rusqlite::Connection;
use serde_json::{json, Value};

const SETTING: &str = "metadati_automatici";

pub(super) fn queue(c: &Connection) -> Res<Value> {
    let profile = readers::mine(c, SETTING)?;
    let ids = if db::setting(c, &profile)?.as_deref() == Some("1") {
        c.prepare("SELECT id FROM libri l WHERE deleted_at IS NULL AND is_desiderata=0
            AND (isbn13 IS NOT NULL OR isbn10 IS NOT NULL OR ean IS NOT NULL OR numero_catalogo IS NOT NULL
              OR EXISTS(SELECT 1 FROM identificatori i WHERE i.libro_id=l.id AND i.schema IN ('wikidata','discogs_release','mb_release','comicvine','tmdb','bgg'))
              OR anno_pubblicazione IS NOT NULL OR EXISTS (SELECT 1 FROM libri_autori a WHERE a.libro_id=l.id))
            ORDER BY id")?.query_map([],|r|r.get::<_,i64>(0))?.collect::<Result<Vec<_>,_>>()?
    } else {
        vec![]
    };
    Ok(json!({"ids":ids,"profilo":profile,"oggi":catalog::today()}))
}
fn check(c: &Connection, body: &Value) -> Res<()> {
    let key = readers::mine(c, SETTING)?;
    if body["profilo"] != key || db::setting(c, &key)?.as_deref() != Some("1") {
        return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova."));
    }
    Ok(())
}
pub(super) fn fill(app: &App, id: i64, body: &Value) -> Res<Value> {
    let before = {
        let c = app.db();
        check(&c, body)?;
        catalog::get(&c, id)?
    };
    let found = super::lookup(app, &before, true)?;
    let data = &found.item["libro"];
    let kind = before["tipo_media"].as_str().unwrap_or("");
    let compatible = data["tipo_media"]
        .as_str()
        .is_none_or(|k| k == kind || (k == "libro" && matches!(kind, "audiolibro" | "fumetto")));
    if !found.sure || !found.same || !compatible {
        return Ok(json!({"completati":[],"ambiguo":true}));
    }
    tx(app, |c| {
        check(c, body)?;
        let b = catalog::get(c, id)?;
        if [
            "titolo",
            "tipo_media",
            "autori",
            "editori",
            "anno_pubblicazione",
            "isbn10",
            "isbn13",
            "ean",
            "numero_catalogo",
            "identificatori",
        ]
        .iter()
        .any(|k| before[*k] != b[*k])
        {
            return Err(Error::new(409, "La scheda è cambiata. Riaprila e riprova."));
        }
        let mut set = json!({});
        let mut keys = vec![];
        for k in catalog::DETAILS {
            if b["extra"][k].is_null()
                && before["extra"][k].is_null()
                && data["extra"][k].is_string()
            {
                set["extra"][k] = data["extra"][k].clone();
                keys.push(k);
            }
        }
        for k in [
            "dimensioni",
            "durata_minuti",
            "paese",
            "interpreti",
            "tracce",
            "sottotitoli",
            "classificazione_eta",
            "codice_regione",
            "piattaforma",
            "giocatori",
            "arco",
            "personaggi",
            "numero_catalogo",
            "luogo_pubblicazione",
            "numero_pagine",
            "original_languages",
            "edizione",
            "formato",
        ] {
            if b[k].is_null() && before[k].is_null() && !data[k].is_null() {
                set[k] = data[k].clone();
                keys.push(k);
            }
        }
        if !keys.is_empty() {
            crate::story::found(found.item["fonti"].as_array().into_iter().flatten().filter_map(Value::as_str));
            catalog::save(c, Some(id), &set)?;
        }
        Ok(json!({"completati":keys,"fonti":found.item["fonti"]}))
    })
}
