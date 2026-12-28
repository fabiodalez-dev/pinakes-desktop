//! Optional catalogue fields use the same allowlist as the editor and full export.
//! A blank value from one source must leave room for the next one.
use crate::{catalog, text};
use serde_json::{json, Map, Value};
type Book = Map<String, Value>;

/// As much of a text as there is room for, ending where an entry of a list ends, or at least a word: half a word reads as another one.
fn fit(v: &str, max: usize) -> &str {
    let Some((end, _)) = v.char_indices().nth(max) else { return v };
    let (head, rest) = v.split_at(end);
    const ENTRY: [char; 4] = [',', ';', '\n', '·'];
    // an entry far back would take most of the text away with it: there the words are the measure
    let at = if rest.starts_with(ENTRY) { Some(end) } else { head.rfind(ENTRY).filter(|i| i * 2 > end) }
        .or_else(|| if rest.starts_with(char::is_whitespace) { Some(end) } else { head.rfind(char::is_whitespace) });
    at.map_or(head, |i| head[..i].trim_end_matches(|c: char| c.is_whitespace() || ENTRY.contains(&c)))
}

pub fn add(b: &mut Book, key: &str, value: &str) {
    let v = text::trim(value);
    if v.is_empty() || !catalog::DETAILS.contains(&key) {
        return;
    }
    let max = if key == "indice" { 20000 } else { 500 };
    let value = fit(v, max).to_string();
    if let Some(fields) = b
        .entry("extra")
        .or_insert_with(|| json!({}))
        .as_object_mut()
    {
        fields.entry(key).or_insert(Value::String(value));
    }
}

pub fn scalar(b: &mut Book, key: &str, v: &Value) {
    match v {
        Value::String(s) => add(b, key, s),
        Value::Number(n) => add(b, key, &n.to_string()),
        _ => {}
    }
}

pub fn joined(v: &Value, key: &str) -> String {
    let mut list = Vec::new();
    for x in v.as_array().into_iter().flatten().take(50) {
        if let Some(s) = x
            .as_str()
            .or_else(|| x[key].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !list.contains(&s) {
                list.push(s)
            }
        }
    }
    list.join(", ")
}

pub fn merge(b: &mut Book, other: &Value) {
    for (k, v) in other.as_object().into_iter().flatten() {
        scalar(b, k, v);
    }
}

pub fn custom(b: &mut Book, d: &Value) {
    for key in catalog::DETAILS {
        // A metadata service cannot add links, a supplier or personal notes.
        if matches!(
            key,
            "file_url"
                | "audio_url"
                | "comment"
                | "note_varie"
                | "source"
                | "barcode"
                | "bcid"
                | "other_call_number"
        ) {
            continue;
        }
        let v = d["extra"].get(key).unwrap_or(&d[key]);
        if v.is_array() {
            add(b, key, &joined(v, "name"))
        } else {
            scalar(b, key, v)
        }
    }
    for (key, source) in [
        ("titolo_originale", "original_title"),
        ("prima_uscita", "first_publish_date"),
        ("data_pubblicazione", "publish_date"),
        ("legatura", "binding"),
        ("formato_audio", "audio_format"),
        ("versione_audio", "abridgement"),
        ("capitoli", "chapter_count"),
        ("studio_audio", "recording_studio"),
        ("generi", "genres"),
        ("materiale", "materials"),
        ("fabbricante", "manufacturer"),
        ("modello", "model"),
        ("meccaniche", "mechanics"),
        ("componenti", "components"),
        ("requisiti", "system_requirements"),
        ("espansioni", "expansions"),
        ("gioco_base", "base_game"),
        ("regole", "rulebook_language"),
    ] {
        if d[source].is_array() {
            add(b, key, &joined(&d[source], "name"))
        } else {
            scalar(b, key, &d[source])
        }
    }
}

pub fn discogs(b: &mut Book, r: &Value) {
    let rows = |k: &str| r[k].as_array().into_iter().flatten();
    let credits = |kind: &str, key: &str, role: &str| {
        rows(kind)
            .filter(|p| {
                p[key]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(role))
            })
            .filter_map(|p| p["name"].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    add(
        b,
        "produttori",
        &credits("extraartists", "role", "producer"),
    );
    add(
        b,
        "stampa",
        &credits("companies", "entity_type_name", "pressed by"),
    );
    add(
        b,
        "matrice",
        &rows("identifiers")
            .filter(|p| p["type"] == "Matrix / Runout")
            .filter_map(|p| p["value"].as_str())
            .collect::<Vec<_>>()
            .join(" · "),
    );
    for (k, s) in [("generi", "genres"), ("stili", "styles")] {
        add(b, k, &joined(&r[s], "name"))
    }
    scalar(b, "data_pubblicazione", &r["released"]);
    let mut count = 0u32;
    for f in rows("formats") {
        count = count.saturating_add(f["qty"].as_str().and_then(|n| n.parse().ok()).unwrap_or(0));
        for x in f["descriptions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let k = match x {
                "Mono" | "Stereo" | "Quadraphonic" => "canali",
                "EP" | "Album" | "Single" | "Compilation" | "LP" => "tipo_uscita",
                _ if x.ends_with(" RPM") => "velocita",
                _ => continue,
            };
            add(b, k, x)
        }
    }
    if count > 0 {
        add(b, "supporti", &count.to_string())
    }
}

pub fn tmdb(b: &mut Book, d: &Value, film: bool) {
    scalar(
        b,
        "titolo_originale",
        &d[if film {
            "original_title"
        } else {
            "original_name"
        }],
    );
    scalar(
        b,
        "prima_uscita",
        &d[if film {
            "release_date"
        } else {
            "first_air_date"
        }],
    );
    for (k, s) in [
        ("stagioni", "number_of_seasons"),
        ("episodi", "number_of_episodes"),
    ] {
        scalar(b, k, &d[s]);
    }
    add(b, "generi", &joined(&d["genres"], "name"));
    add(b, "lingue_audio", &joined(&d["spoken_languages"], "name"));
    crate::scrape::put(b, "paese", joined(&d["production_countries"], "name"));
    for (k, jobs) in [
        ("sceneggiatura", &["Screenplay", "Writer", "Teleplay"][..]),
        ("fotografia", &["Director of Photography"]),
        ("musiche", &["Original Music Composer"]),
        ("produttori", &["Producer", "Executive Producer"]),
        ("montaggio", &["Editor"]),
    ] {
        let mut names = vec![];
        for p in d["credits"]["crew"].as_array().into_iter().flatten() {
            if p["job"].as_str().is_some_and(|job| jobs.contains(&job)) {
                if let Some(name) = p["name"].as_str().filter(|n| !names.contains(n)) {
                    names.push(name)
                }
            }
        }
        add(b, k, &names.join(", "));
    }
}

// The additional labels fit into one Wikidata call. Missing translations or
// network failure must not discard the primary record.
pub fn wikidata(web: &dyn crate::scrape::Fetch, b: &mut Book, e: &Value, lang: &str, kind: &str) {
    use crate::items::{entities, first, ids, label, word};
    let fields: &[(&str, &str)] = match kind {
        "gioco" => &[
            ("meccaniche", "P4151"),
            ("modalita", "P404"),
            ("generi", "P136"),
            ("soggetti", "P921"),
            ("componenti", "P527"),
        ],
        "videogioco" => &[
            ("modalita", "P404"),
            ("motore", "P408"),
            ("meccaniche", "P4151"),
            ("generi", "P136"),
            ("musiche", "P86"),
            ("distributore", "P750"),
            ("sceneggiatura", "P58"),
            ("produttori", "P162"),
            ("ambientazione", "P840"),
        ],
        "dvd" => &[
            ("musiche", "P86"),
            ("fotografia", "P344"),
            ("montaggio", "P1040"),
            ("sceneggiatura", "P58"),
            ("produttori", "P162"),
            ("distributore", "P750"),
            ("ambientazione", "P840"),
            ("generi", "P136"),
        ],
        "altro" => &[
            ("categoria", "P31"),
            ("materiale", "P186"),
            ("tecnica", "P2079"),
            ("fabbricante", "P176"),
            ("origine", "P1071"),
            ("diritti", "P275"),
            ("soggetti", "P921"),
        ],
        _ => &[("soggetti", "P921"), ("ambientazione", "P840")],
    };
    if let Some(t) = first(e, "P1476") {
        scalar(b, "titolo_originale", &t["value"]["text"]);
    }
    if let Some(t) = first(e, "P577") {
        let v = &t["value"];
        let end = match v["precision"].as_i64() {
            Some(11) => 10,
            Some(10) => 7,
            Some(9) => 4,
            _ => 0,
        };
        if let Some(date) = v["time"]
            .as_str()
            .and_then(|s| s.strip_prefix('+'))
            .and_then(|s| s.get(..end))
        {
            add(b, "prima_uscita", date);
        }
    }
    if let Some(n) = word(e, "P243") {
        add(b, "oclc", &n)
    }
    let wanted = fields
        .iter()
        .map(|(key, p)| {
            (
                *key,
                ids(e, p)
                    .into_iter()
                    .filter(|q| re!(r"^Q\d+$").is_match(q))
                    .take(5)
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    let need = wanted
        .iter()
        .flat_map(|(_, v)| v.iter().cloned())
        .collect::<Vec<_>>();
    if let Ok(labels) = entities(web, &need, "labels", lang) {
        for (k, v) in wanted {
            add(
                b,
                k,
                &v.iter()
                    .map(|id| label(&labels[id], lang))
                    .filter(|n| !n.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
    }
}

pub fn object(
    web: &dyn crate::scrape::Fetch,
    id: &str,
    lang: &str,
    kind: &str,
) -> crate::Res<Value> {
    use crate::items::{down, entities, label};
    if !re!(r"^Q\d{1,12}$").is_match(id) {
        return Err(crate::Error::new(422, "Valore non valido."));
    }
    let l = if lang.is_empty() { "it" } else { lang };
    let data = entities(web, &[id.into()], "labels%7Cclaims%7Csitelinks", l).map_err(down)?;
    let e = &data[id];
    let mut b = Book::new();
    if !e["claims"].is_object() {
        return Err(crate::Error::new(404, "Elemento non trovato."));
    }
    crate::scrape::put(&mut b, "titolo", label(e, l));
    wikidata(web, &mut b, e, l, kind);
    Ok(json!({"libro":b,"fonti":["Wikidata"]}))
}
