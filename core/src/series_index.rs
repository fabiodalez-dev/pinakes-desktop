//! Series indexes from catalogues. Only numbered works count. A result list's order is never a series order.
use crate::{
    catalog, collections, db, items, routes,
    scrape::{enc, get_json, Fetch},
    services, text, App, Error, Res,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Found = Result<Vec<Index>, String>;
type Titles = BTreeMap<i64, String>;

#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) struct Index {
    fonte: String,
    codice: String,
    nome: String,
    titoli: Titles,
    #[serde(default)]
    descrizione: String,
    #[serde(default)]
    pagina: String,
    #[serde(default)]
    esclusi: BTreeSet<i64>,
    #[serde(default)]
    editori: BTreeSet<String>,
    #[serde(default)]
    aggiornato: String,
}

fn norm(s: &str) -> String {
    text::fold(s)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn word(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn position(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| word(v).parse().ok())
        .filter(|n| (1..=9999).contains(n))
}
fn valid_id(id: &str, source: &str) -> bool {
    match source {
        "Wikidata" => re!(r"^Q[1-9][0-9]{0,11}$").is_match(id),
        "Open Library" => re!(r"^OL[1-9][0-9]{0,11}L$").is_match(id),
        _ => false,
    }
}

impl Index {
    fn new(source: &str, id: &str, name: String) -> Self {
        Self {
            fonte: source.into(),
            codice: id.into(),
            nome: name,
            ..Default::default()
        }
    }
    fn add(&mut self, n: i64, title: &str) {
        let title = text::collapse(title);
        if title.is_empty() || title.len() > 2000 || self.esclusi.contains(&n) {
            return;
        }
        if self.titoli.get(&n).is_some_and(|t| norm(t) != norm(&title)) {
            self.esclusi.insert(n);
            self.titoli.remove(&n);
        } else {
            self.titoli.insert(n, title);
        }
    }
    fn valid(&self) -> bool {
        valid_id(&self.codice, &self.fonte)
            && !self.nome.is_empty()
            && self.nome.len() <= 1000
            && self.descrizione.len() <= 40000
            && (self.pagina.is_empty()
                || re!(r"^https://[a-z]{2,3}\.wikipedia\.org/wiki/[^\s]+$").is_match(&self.pagina))
            && !self.titoli.is_empty()
            && self.titoli.len() <= 9999
            && self.titoli.iter().all(|(n, t)| {
                (1..=9999).contains(n)
                    && !t.is_empty()
                    && t.len() <= 2000
                    && text::collapse(t) == *t
            })
    }
}

fn wikidata(web: &dyn Fetch, q: &str, lang: &str) -> Found {
    let found = items::wikidata(
        web,
        &format!("wbsearchentities&language={lang}&limit=5&search={}", enc(q)),
    )?;
    if found["error"].is_object() {
        return Err("Wikidata".into());
    }
    let ids: Vec<String> = list(&found["search"])
        .iter()
        .map(|x| word(&x["id"]))
        .filter(|s| valid_id(s, "Wikidata"))
        .take(5)
        .map(String::from)
        .collect();
    let data = items::entities(
        web,
        &ids,
        "labels%7Cclaims%7Cdescriptions%7Csitelinks",
        lang,
    )?;
    let mut out = vec![];
    let mut inverse = vec![];
    let mut works = BTreeSet::new();
    let mut numbered = Vec::new();
    for id in ids {
        let entry = &data[&id];
        // Film and television adaptations often share the book titles and their sequence.
        if items::ids(entry, "P31")
            .iter()
            .any(|id| matches!(id.as_str(), "Q24856" | "Q5398426" | "Q11424" | "Q7889"))
        {
            continue;
        }
        let name = items::label(entry, lang);
        if name.is_empty() {
            continue;
        }
        let mut positions = vec![];
        for part in list(&entry["claims"]["P527"]) {
            let item = word(&part["mainsnak"]["datavalue"]["value"]["id"]);
            if part["rank"] == "deprecated" || !valid_id(item, "Wikidata") {
                continue;
            }
            let ordinals = list(&part["qualifiers"]["P1545"]);
            if ordinals.len() != 1 {
                continue;
            }
            if let Some(n) = position(&ordinals[0]["datavalue"]["value"]) {
                if works.len() >= 500 {
                    break;
                }
                works.insert(item.to_owned());
                positions.push((n, item.to_owned()));
            }
        }
        if positions.is_empty() && norm(&name) == norm(q) {
            inverse.push(format!("wd:{id}"));
        }
        let mut index = Index::new("Wikidata", &id, name);
        index.descrizione = [lang, "it", "en"]
            .iter()
            .map(|l| word(&entry["descriptions"][*l]["value"]))
            .find(|v| !v.is_empty())
            .unwrap_or_default()
            .into();
        numbered.push((index, positions));
    }
    // Some works point back to their series instead of the series listing its parts.
    if !inverse.is_empty() {
        let query = format!(
            "SELECT ?s ?w ?n WHERE {{ VALUES ?s {{ {} }} ?w p:P179 ?st . ?st ps:P179 ?s ; pq:P1545 ?n ; wikibase:rank ?rank . FILTER(?rank != wikibase:DeprecatedRank) }} ORDER BY ?s ?n LIMIT 500",
            inverse.join(" ")
        );
        let url = format!(
            "https://query.wikidata.org/sparql?format=json&query={}",
            enc(&query)
        );
        let answer = match get_json(web, &url, None) {
            Ok(d) => d.unwrap_or_default(),
            Err(e) if works.is_empty() => return Err(e),
            Err(_) => Value::Null,
        };
        for row in list(&answer["results"]["bindings"]) {
            let id = word(&row["s"]["value"]).rsplit('/').next().unwrap_or("");
            let w = word(&row["w"]["value"]).rsplit('/').next().unwrap_or("");
            if !valid_id(w, "Wikidata") {
                continue;
            }
            let Some(n) = position(&row["n"]["value"]) else {
                continue;
            };
            if let Some((_, positions)) = numbered.iter_mut().find(|(i, _)| i.codice == id) {
                works.insert(w.to_owned());
                positions.push((n, w.to_owned()));
            }
        }
    }
    let mut titles = BTreeMap::new();
    for chunk in works.into_iter().collect::<Vec<_>>().chunks(50) {
        let labels = items::entities(web, chunk, "labels", lang)?;
        for w in chunk {
            titles.insert(w.clone(), items::label(&labels[w], lang));
        }
    }
    for (mut index, positions) in numbered {
        for (n, item) in positions {
            if let Some(t) = titles.get(&item) {
                index.add(n, t);
            }
        }
        if index.valid() {
            if out.is_empty() && norm(&index.nome) == norm(q) {
                if let Ok(Some((intro, link))) =
                    crate::authors::story(web, &data[&index.codice], lang)
                {
                    index.descrizione = intro;
                    index.pagina = link;
                }
            }
            out.push(index);
        }
    }
    Ok(out)
}

fn ol_page(web: &dyn Fetch, q: &str, page: usize) -> Result<Value, String> {
    let url = format!(
        "https://openlibrary.org/search.json?q={}&fields=key,title,series_key,series_name,series_position,publisher&limit=100&page={page}",
        enc(q)
    );
    Ok(get_json(web, &url, None)?.unwrap_or_default())
}
fn open_library(web: &dyn Fetch, q: &str) -> Found {
    let term = q.replace(['"', '\\'], " ");
    let result = ol_page(web, &format!("series:\"{term}\""), 1)?;
    let mut candidates = BTreeMap::new();
    for work in list(&result["docs"]) {
        let keys = list(&work["series_key"]);
        let names = list(&work["series_name"]);
        if keys.len() != 1 || names.len() != 1 {
            continue;
        }
        let (key, name) = (word(&keys[0]), word(&names[0]));
        if valid_id(key, "Open Library") && norm(name) == norm(q) {
            candidates.entry(key).or_insert(name);
        }
    }
    let mut out = vec![];
    for (id, name) in candidates.into_iter().take(3) {
        let mut index = Index::new("Open Library", id, name.to_string());
        for page in 1..=10 {
            let answer = ol_page(web, &format!("series_key:{id}"), page)?;
            let docs = list(&answer["docs"]);
            for work in docs {
                // Multi-series arrays are not guaranteed to preserve matching offsets.
                if list(&work["series_key"]).len() != 1
                    || work["series_key"][0] != id
                    || list(&work["series_position"]).len() != 1
                {
                    continue;
                }
                let Some(n) = position(&work["series_position"][0]) else {
                    continue;
                };
                index.add(n, word(&work["title"]));
                index.editori.extend(
                    list(&work["publisher"])
                        .iter()
                        .map(word)
                        .filter(|s| !s.is_empty() && s.len() < 256)
                        .take(100)
                        .map(norm),
                );
            }
            if docs.len() < 100 || answer["numFound"].as_u64().unwrap_or(0) <= page as u64 * 100 {
                break;
            }
        }
        if index.valid() {
            if let Ok(Some(meta)) = get_json(
                web,
                &format!("https://openlibrary.org/series/{id}.json"),
                None,
            ) {
                let d = &meta["description"];
                let desc = d.as_str().unwrap_or_else(|| word(&d["value"]));
                index.descrizione = text::html_to_plain(desc).chars().take(8000).collect();
            }
            out.push(index);
        }
    }
    Ok(out)
}

fn saved(x: &Value) -> Option<Index> {
    serde_json::from_str::<Index>(x["indice_online"].as_str()?)
        .ok()
        .filter(Index::valid)
}

/// Local corrections (including explicit exclusions) always take precedence.
pub(crate) fn combined(x: &Value) -> Res<BTreeMap<i64, Option<String>>> {
    let mut titles = BTreeMap::new();
    if let Some(index) = saved(x) {
        for (n, title) in index.titoli {
            if x["volumi"].as_i64().is_none_or(|total| n <= total) {
                titles.insert(n, Some(title));
            }
        }
    }
    titles.extend(collections::reference(word(&x["indice_volumi"]))?);
    Ok(titles)
}

pub(crate) fn infer(x: &Value, books: &mut [Value]) -> Res<()> {
    if x["indice_online"].is_null() {
        return Ok(());
    }
    let mut by_title = BTreeMap::new();
    for (n, t) in combined(x)? {
        if let Some(t) = t {
            by_title.entry(norm(&t)).and_modify(|v| *v = 0).or_insert(n);
        }
    }
    for b in books.iter_mut() {
        if !word(&b["numero_serie"]).is_empty() {
            continue;
        }
        if let Some(&n) = by_title.get(&norm(word(&b["titolo"]))).filter(|n| **n > 0) {
            b["numero_serie"] = json!(n.to_string());
            b["numero_dedotto"] = json!(true);
        }
    }
    books.sort_by_key(|b| {
        collections::said(word(&b["numero_serie"]))
            .first()
            .copied()
            .unwrap_or(i64::MAX)
    });
    Ok(())
}

pub(crate) fn info(x: &mut Value) {
    if x["indice_online"] == "" {
        x["scollegato"] = json!(true);
    }
    if let Some(index) = saved(x) {
        x["online"] = json!({"descrizione":index.descrizione,"pagina":index.pagina,"fonte":index.fonte,"codice":index.codice,"nome":index.nome,"aggiornato":index.aggiornato,"numero":index.titoli.len()});
        x["parziale"] = json!(x["volumi"].is_null());
    }
}

fn wrong() -> Error {
    Error::new(422, "Valore non valido.")
}
fn stale() -> Error {
    Error::new(409, "La scheda è cambiata. Riaprila e riprova.")
}
fn stamp(s: &Value) -> Value {
    json!([
        s["nome"],
        s["volumi"],
        s["indice_volumi"],
        s["indice_online"]
    ])
}
fn store(c: &Connection, id: i64, mut index: Index) -> Res<()> {
    if !index.valid() {
        return Err(wrong());
    }
    index.aggiornato = catalog::today();
    index.editori.clear();
    index.esclusi.clear();
    c.execute(
        "UPDATE main.collane SET indice_online=?1 WHERE id=?2",
        params![json!(index).to_string(), id],
    )?;
    Ok(())
}

pub fn apply(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let s = catalog::entity_get(c, "series", id)?;
    if b["versione"] != stamp(&s) {
        return Err(stale());
    }
    if b["scollega"] == true {
        c.execute("UPDATE main.collane SET indice_online='' WHERE id=?", [id])?;
    } else {
        let index: Index = serde_json::from_value(b["indice"].clone()).map_err(|_| wrong())?;
        store(c, id, index)?;
    }
    Ok(json!({"salvato":true}))
}

fn assess(s: &Value, books: &[Value], publishers: &BTreeSet<String>, mut index: Index) -> Value {
    let mut matches = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    let mut numbered = 0;
    for b in books.iter().filter(|b| b["is_desiderata"] == 0) {
        let title = norm(word(&b["titolo"]));
        if title.is_empty() {
            continue;
        }
        let numbers = collections::said(word(&b["numero_serie"]));
        if numbers.len() == 1 {
            let n = numbers[0];
            if let Some(t) = index.titoli.get(&n) {
                if norm(t) == title {
                    matches.insert(n);
                    numbered += 1;
                } else {
                    conflicts.insert(n);
                }
            }
        } else if word(&b["numero_serie"]).is_empty() {
            let found: Vec<_> = index
                .titoli
                .iter()
                .filter(|(_, t)| norm(t) == title)
                .collect();
            if let [(n, _)] = found.as_slice() {
                matches.insert(**n);
            }
        }
    }
    let different = !index.editori.is_empty()
        && !publishers.is_empty()
        && index.editori.is_disjoint(publishers);
    let aligned = s["volumi"]
        .as_i64()
        .is_none_or(|total| index.titoli.keys().all(|n| *n <= total));
    let safe = books.iter().any(|b| {
        matches!(word(&b["tipo_media"]), "libro" | "audiolibro" | "fumetto")
            && b["is_desiderata"] == 0
    }) && norm(word(&s["nome"])) == norm(&index.nome)
        && !different
        && conflicts.is_empty()
        && index.esclusi.is_empty()
        && aligned
        && index.titoli.len() > 1
        && (numbered > 0
            || matches.len() >= 2
            || (matches.len() == 1
                && books.len() == 1
                && s["volumi"].as_u64() == Some(index.titoli.len() as u64)));
    let excluded = index.esclusi.len();
    index.editori.clear();
    index.esclusi.clear();
    json!({"indice":index,"coincidenze":matches,"conflitti":conflicts,"editore_diverso":different,"ambiguo":excluded,"sicuro":safe})
}

pub fn search(app: &App, id: i64, b: &Value) -> Res<Value> {
    let auto = b["automatico"] == true;
    let (s, lang, off, enabled) = {
        let c = app.db();
        (
            catalog::entity_get(&c, "series", id)?,
            db::setting(&c, "lingua")?.unwrap_or_default(),
            db::setting(&c, services::OFF)?.unwrap_or_default(),
            db::setting(&c, "indici_automatici")?.as_deref() != Some("0"),
        )
    };
    if auto && !enabled {
        return Ok(json!({"disattivato":true}));
    }
    let q = if word(&b["q"]).is_empty() || auto {
        word(&s["nome"])
    } else {
        word(&b["q"])
    };
    if q.chars().count() > 200 || norm(q).is_empty() {
        return Err(wrong());
    }
    let lang = if re!(r"^[a-z]{2,3}$").is_match(&lang) {
        lang.as_str()
    } else {
        "it"
    };
    let web = routes::web(app)?;
    let wd = !services::is_off(&off, "wikidata");
    let ol = !services::is_off(&off, "openlibrary");
    if !wd && !ol {
        return Ok(json!({"disattivato":true}));
    }
    // No DB lock is held during either network call.
    let (a, b) = std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            if wd {
                wikidata(&*web, q, lang)
            } else {
                Ok(vec![])
            }
        });
        let second = if ol {
            open_library(&*web, q)
        } else {
            Ok(vec![])
        };
        (
            first.join().unwrap_or_else(|_| Err("Wikidata".into())),
            second,
        )
    });
    let mut errors = vec![];
    if a.is_err() {
        errors.push("Wikidata");
    }
    if b.is_err() {
        errors.push("Open Library");
    }
    let found = a
        .unwrap_or_default()
        .into_iter()
        .chain(b.unwrap_or_default());
    routes::tx(app, |c| {
        if stamp(&s) != stamp(&catalog::entity_get(c, "series", id)?) {
            return Err(stale());
        }
        let books = collections::volumes(c, id)?;
        let ids: Vec<_> = books
            .iter()
            .filter(|b| b["is_desiderata"] == 0)
            .map(|b| &b["id"])
            .collect();
        let houses = catalog::rows(
            c,
            "SELECT DISTINCT e.nome FROM libri_editori l JOIN editori e ON e.id=l.editore_id WHERE l.libro_id IN (SELECT value FROM json_each(?))",
            &[json!(ids).to_string().into()],
        )?;
        let publishers = houses.iter().map(|x| norm(word(&x["nome"]))).collect();
        let mut choices: Vec<_> = found
            .map(|idx| assess(&s, &books, &publishers, idx))
            .collect();
        choices.sort_by_key(|v| {
            std::cmp::Reverse((v["sicuro"] == true, list(&v["coincidenze"]).len()))
        });
        let mut saved = false;
        let best = choices.first().filter(|x| x["sicuro"] == true);
        if auto
            && s["indice_online"].is_null()
            && word(&s["indice_volumi"]).is_empty()
            && db::setting(c, "indici_automatici")?.as_deref() != Some("0")
            && db::setting(c, services::OFF)?.unwrap_or_default() == off
        {
            if let Some(best) = best.filter(|best| {
                choices.iter().skip(1).all(|x| {
                    x["sicuro"] != true || x["indice"]["titoli"] == best["indice"]["titoli"]
                })
            }) {
                store(
                    c,
                    id,
                    serde_json::from_value(best["indice"].clone()).map_err(|_| wrong())?,
                )?;
                saved = true;
            }
        }
        Ok(json!({"items":choices,"errori":errors,"salvato":saved,"versione":stamp(&s)}))
    })
}
