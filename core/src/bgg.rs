//! XML API2. Only a BoardGameGeek identifier goes to the service.
use crate::{
    metadata,
    scrape::{person, put, Fetch},
    text,
};
use quick_xml::{events::Event, Reader};
use serde_json::{json, Map, Value};

pub fn read(web: &dyn Fetch, id: &str, token: &str) -> Result<Option<Map<String, Value>>, String> {
    if !re!(r"^\d{1,9}$").is_match(id) {
        return Ok(None);
    }
    let page = web.get(
        &format!("https://boardgamegeek.com/xmlapi2/thing?id={id}"),
        Some(("Authorization", &format!("Bearer {token}"))),
    )?;
    match page.status {
        200 => parse(&page.bytes, id),
        404 => Ok(None),
        401 | 403 => Err("bgg".into()),
        n => Err(format!("HTTP {n}")),
    }
}
pub fn state(web: &dyn Fetch, token: &str) -> &'static str {
    match read(web, "13", token) {
        Ok(Some(_)) => "ok",
        Err(s) if s == "bgg" => "rifiutato",
        _ => "muto",
    }
}

fn parse(bytes: &[u8], id: &str) -> Result<Option<Map<String, Value>>, String> {
    let mut b = Map::new();
    let mut reader = Reader::from_reader(bytes);
    let mut data = std::collections::BTreeMap::<String, Vec<String>>::new();
    let mut inside = false;
    let mut buf = Vec::new();
    loop {
        match reader
            .read_event_into(&mut buf)
            .map_err(|e| e.to_string())?
        {
            Event::Eof => return Ok(None),
            Event::End(x) if x.name().as_ref() == b"item" && inside => break,
            Event::Start(x) | Event::Empty(x) => {
                let attr = |name: &str| {
                    x.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == name.as_bytes())
                        .map(|a| text::decode_entities(&String::from_utf8_lossy(&a.value)))
                        .unwrap_or_default()
                };
                if x.name().as_ref() == b"item" {
                    inside = attr("id") == id
                        && matches!(attr("type").as_str(), "boardgame" | "boardgameexpansion");
                    continue;
                }
                if !inside {
                    continue;
                }
                let value = attr("value");
                if value.is_empty() {
                    continue;
                }
                let key = match x.name().as_ref() {
                    b"name" if attr("type") == "primary" => {
                        put(&mut b, "titolo", value);
                        continue;
                    }
                    b"link" => match attr("type").as_str() {
                        "boardgamemechanic" => "meccaniche",
                        "boardgamecategory" => "generi",
                        "boardgameexpansion" if attr("inbound") == "true" => "gioco_base",
                        "boardgameexpansion" => "espansioni",
                        "boardgamedesigner" => {
                            person(&mut b, &value, "principale");
                            continue;
                        }
                        "boardgameartist" => {
                            person(&mut b, &value, "illustratore");
                            continue;
                        }
                        "boardgamepublisher" => "editori",
                        _ => continue,
                    },
                    b"yearpublished" => "anno_pubblicazione",
                    b"minplayers" => "min",
                    b"maxplayers" => "max",
                    b"playingtime" => "durata_minuti",
                    b"minage" => "eta",
                    _ => continue,
                };
                let group = data.entry(key.into()).or_default();
                if group.len() < 40 && !group.contains(&value) {
                    group.push(value)
                }
            }
            _ => {}
        }
        buf.clear();
    }
    if !b.contains_key("titolo") {
        return Ok(None);
    }
    let num = |key: &str| {
        data.get(key)?
            .first()?
            .parse::<u16>()
            .ok()
            .filter(|n| *n > 0)
    };
    for k in ["anno_pubblicazione", "durata_minuti"] {
        if let Some(n) = num(k) {
            put(&mut b, k, n)
        }
    }
    if let Some(n) = num("eta") {
        put(&mut b, "classificazione_eta", format!("{n}+"))
    }
    if let (Some(a), Some(z)) = (num("min"), num("max")) {
        put(
            &mut b,
            "giocatori",
            if a == z {
                a.to_string()
            } else {
                format!("{a}-{z}")
            },
        )
    }
    if let Some(names) = data.get("editori") {
        b.insert("editori".into(), json!(names));
    }
    for k in ["generi", "meccaniche", "espansioni", "gioco_base"] {
        if let Some(names) = data.get(k) {
            metadata::add(&mut b, k, &names.join(", "));
        }
    }
    b.insert("tipo_media".into(), json!("gioco"));
    b.insert("identificatori".into(), json!({"bgg":id}));
    Ok(Some(b))
}

#[cfg(test)]
mod tests {
    #[test]
    fn details_of_the_requested_game_only() {
        let xml=br#"<items><item type="boardgame" id="13"><name type="primary" value="Catan"/><minplayers value="3"/><maxplayers value="4"/><link type="boardgamemechanic" value="Trade &amp; build"/><link type="boardgameexpansion" value="Cities"/></item></items>"#;
        assert!(super::parse(xml, "23").unwrap().is_none());
        let b = super::parse(xml, "13").unwrap().unwrap();
        assert_eq!(b["extra"]["meccaniche"], "Trade & build");
        assert_eq!(b["extra"]["espansioni"], "Cities");
        assert_eq!(b["giocatori"], "3-4");
    }
}
