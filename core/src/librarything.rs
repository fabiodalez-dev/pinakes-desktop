//! Explicit lookups only. An ISBN returned here may be a different translation
//! or edition, so its metadata must never be merged into the current copy.
use crate::{
    db, isbn, routes,
    scrape::{self, Fetch},
    services, App, Res,
};
use quick_xml::{events::Event, Reader};
use serde_json::{json, Value};

pub const MASK: &str = "••••••••";
type Answer = Result<Value, &'static str>;

pub fn query(app: &App, action: &str, body: &Value) -> Res<Value> {
    let key = {
        let c = app.db();
        if services::is_off(
            &db::setting(&c, services::OFF)?.unwrap_or_default(),
            "librarything",
        ) {
            return Ok(json!({"stato":"spento"}));
        }
        db::setting(&c, "librarything_key")?.unwrap_or_default()
    };
    if key.is_empty() {
        return Ok(json!({"stato":"assente"}));
    }
    let mut result = match request(&*app.web, &key, action, body) {
        Ok(v) => v,
        Err(status) => return Ok(json!({"stato":status})),
    };
    if action != "test" {
        for row in result["items"].as_array_mut().into_iter().flatten() {
            if let Some(code) = row["codice"].as_str() {
                row["locale"] = routes::owned(app, code)?;
            }
        }
    }
    if body["titoli"] == true && matches!(action, "talpa" | "recommend") {
        if let Some(rows) = result["items"].as_array_mut() {
            titles(&*routes::web(app)?, rows);
        }
    }
    result["stato"] = json!("ok");
    Ok(result)
}

fn request(web: &dyn Fetch, token: &str, action: &str, body: &Value) -> Answer {
    let text = body["q"].as_str().unwrap_or("").trim();
    if text.len() > 800 || (action != "test" && text.is_empty()) {
        return Err("strano");
    }
    let (path, key) = match action {
        "test" => ("_/thingISBN/0441172717".to_string(), "@librarything"),
        "editions" => {
            if let Some(code) = isbn::typed(text) {
                (format!("_/thingISBN/{code}"), "@librarything")
            } else {
                if matches!(text, "." | "..") {
                    return Err("strano");
                }
                (
                    format!("_/thingTitle/{}", scrape::enc(text)),
                    "@librarything",
                )
            }
        }
        "talpa" => (
            format!("talpa.php?limit=12&search={}", scrape::enc(text)),
            "?token",
        ),
        "recommend" => {
            let mut books = vec![];
            let mut media = vec![];
            let codes: Vec<_> = text
                .split([',', '\n', '،', '，'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if codes.is_empty() || codes.len() > 25 {
                return Err("codici");
            }
            for code in codes {
                if let Some(i) = isbn::typed(code) {
                    books.push(i);
                } else if let Some(e) = isbn::normalize_ean(code).filter(|s| s.starts_with('0')) {
                    media.push(e[1..].to_string());
                } else {
                    return Err("codici");
                }
            }
            let mut p = "multirecommendations.php?v=2&maxItems=12&maxPerAuthor=2".to_string();
            if !books.is_empty() {
                p.push_str(&format!("&isbns={}", books.join(",")));
            }
            if !media.is_empty() {
                p.push_str(&format!("&upcs={}", media.join(",")));
            }
            (p, "?apiKey")
        }
        _ => return Err("strano"),
    };
    let p = web
        .get_within(
            &format!("https://www.librarything.com/api/{path}"),
            Some((key, token)),
            20,
        )
        .map_err(|_| "muto")?;
    match p.status {
        403 if String::from_utf8_lossy(&p.bytes).contains("LibraryThing | High traffic") => {
            return Err("muto")
        }
        401 | 403 => return Err("rifiutato"),
        429 => return Err("finito"),
        500..=599 => return Err("muto"),
        200 | 400 => (),
        _ => return Err("strano"),
    }
    if key == "@librarything" {
        return editions(&p.bytes);
    }
    let data: Value = serde_json::from_slice(&p.bytes).map_err(|_| "strano")?;
    if !data["error"].is_null() {
        return Err(match data["error"]["code"].to_string().trim_matches('"') {
            "1" | "2" => "rifiutato",
            "101" => "finito",
            "102" => "attendi",
            _ => "muto",
        });
    }
    let list = if action == "talpa" {
        &data["response"]["resultlist"]
    } else {
        &data["recommendations"]
    };
    if list.is_null() && data["response"]["results"] == 0 {
        return Ok(json!({"items":[]}));
    }
    // The title in Talpa's response is for debugging only. Use local records instead.
    let items: Vec<_> = list
        .as_array()
        .ok_or("strano")?
        .iter()
        .take(12)
        .filter_map(|row| {
            let work = work_id(&row["work_id"]).or_else(|| work_id(&row["work"]))?;
            let i = row["isbns"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .find_map(isbn::typed);
            let u = row["upcs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .find_map(isbn::normalize_ean);
            Some(json!({"opera":work,"codice":i.or(u)}))
        })
        .collect();
    Ok(json!({"items":items, "opera":work_id(&data["request"][0]["work"])}))
}

fn work_id(v: &Value) -> Option<String> {
    services::number("librarything", v.to_string().trim_matches('"'))
}

fn editions(bytes: &[u8]) -> Answer {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);
    reader.config_mut().expand_empty_elements = true;
    let mut codes = Vec::new();
    let mut work = None;
    let mut tag = String::new();
    let mut known = false;
    let mut depth = 0;
    loop {
        match reader.read_event().map_err(|_| "strano")? {
            Event::Start(ref e) => {
                tag = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if tag == "error" {
                    return Err("token");
                }
                if matches!(
                    tag.as_str(),
                    "isbnlist" | "isbn" | "work" | "thingtitle" | "thingisbn"
                ) {
                    known = true;
                }
                for a in e.attributes().flatten() {
                    if matches!(
                        a.key.as_ref(),
                        b"work" | b"workcode" | b"workid" | b"url" | b"link"
                    ) {
                        work = work.or_else(|| {
                            services::number("librarything", &String::from_utf8_lossy(&a.value))
                        });
                    }
                }
                depth += 1;
            }
            Event::End(_) => {
                tag.clear();
                depth -= 1;
            }
            Event::Text(s) => {
                let text = s.decode().map_err(|_| "strano")?;
                if tag == "isbn" {
                    if let Some(i) = isbn::variants(&text).1 {
                        if codes.len() < 100 && !codes.contains(&i) {
                            codes.push(i);
                        }
                    }
                } else if matches!(
                    tag.as_str(),
                    "work" | "workcode" | "workid" | "url" | "link"
                ) {
                    work = work.or_else(|| services::number("librarything", &text));
                }
            }
            Event::Eof => break,
            _ => (),
        }
    }
    if !known || depth != 0 {
        return Err("strano");
    }
    Ok(
        json!({"opera":work,"items":codes.into_iter().map(|i|json!({"codice":i})).collect::<Vec<_>>()}),
    )
}

// Talpa's debug titles are not bibliographic data. Match external identifiers in
// one search, and keep the original results if Open Library is unavailable.
fn titles(web: &dyn Fetch, rows: &mut [Value]) {
    let codes: Vec<_> = rows
        .iter()
        .filter(|row| row["locale"].is_null())
        .filter_map(|row| isbn::variants(row["codice"].as_str()?).1)
        .collect();
    if codes.is_empty() {
        return;
    }
    let q = scrape::enc(&format!("isbn:({})", codes.join(" OR ")));
    let url =
        format!("https://openlibrary.org/search.json?q={q}&fields=isbn,title,author_name&limit=12");
    let Ok(page) = web.get_within(&url, None, 6) else {
        return;
    };
    if page.status != 200 {
        return;
    }
    let Ok(data) = serde_json::from_slice::<Value>(&page.bytes) else {
        return;
    };
    for doc in data["docs"].as_array().into_iter().flatten() {
        let Some(name) = doc["title"].as_str().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let numbers = doc["isbn"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<std::collections::HashSet<_>>();
        for row in rows
            .iter_mut()
            .filter(|v| v["locale"].is_null() && v["titolo"].is_null())
        {
            let (ten, thirteen) = isbn::variants(row["codice"].as_str().unwrap_or(""));
            if [ten, thirteen]
                .iter()
                .flatten()
                .any(|i| numbers.contains(i.as_str()))
            {
                row["titolo"] = json!(name.chars().take(240).collect::<String>());
                row["autore"] = json!(doc["author_name"][0]
                    .as_str()
                    .map(|s| s.chars().take(120).collect::<String>()));
            }
        }
    }
}
