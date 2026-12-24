//! Records what the catalogues answer today, for the tests.
//! cargo run -p pinakes-core --example record -- core/tests/fixtures
use pinakes_core::items;
use pinakes_core::scrape::{by_isbn, by_text, Fetch, Key, Keys, Page, Web};

struct Tape(Web, std::path::PathBuf);

impl Fetch for Tape {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        let p = self.0.get(url, key)?;
        if p.status == 200 && !url.contains("goodreads.com") {
            let bytes = if url.contains("wikidata.org") { slim(&p.bytes) } else { p.bytes.clone() };
            std::fs::write(self.1.join(pinakes_core::scrape::recorded_name(url)), bytes).unwrap();
        }
        Ok(p)
    }
}

/// A film on Wikidata is hundreds of kilobytes: only what the app reads is kept.
fn slim(b: &[u8]) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_slice(b).unwrap();
    for e in v["entities"].as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
        if let Some(c) = e["claims"].as_object_mut() {
            c.retain(|k, _| ["P57", "P161", "P272", "P495", "P364", "P136", "P577", "P2047"].contains(&k.as_str()));
            for x in c.values_mut().flat_map(|x| x.as_array_mut().unwrap()) {
                *x = serde_json::json!({ "rank": x["rank"], "mainsnak": { "datavalue": x["mainsnak"]["datavalue"] } });
            }
        }
        if let Some(l) = e["sitelinks"].as_object_mut() { l.retain(|k, _| ["itwiki", "enwiki", "frwiki", "dewiki", "dawiki"].contains(&k.as_str())); }
    }
    serde_json::to_vec(&v).unwrap()
}

fn main() {
    let t = Tape(Web::new(), std::env::args().nth(1).expect("folder").into());
    let old = std::env::args().nth(2).is_none();
    for i in ["9788807900389", "9780141439518", "9782070360024", "9783518368541", "9788806219352", "9780261103252"].into_iter().filter(|_| old) {
        println!("{i} {}", by_isbn(&t, i, &Keys::default()).map(|v| v["fonti"].to_string()).unwrap_or_else(|e| e.msg.to_string()));
    }
    println!("{}", by_text(&t, "nome della rosa eco", &Keys { lingua: "it".into(), ..Default::default() }).map(|v| v["items"].as_array().unwrap().len()).unwrap_or(0));
    // in the libraries asked last: a Norwegian book, and an American one
    for i in ["9788205389823", "9780880381734"] {
        println!("{i} {}", by_isbn(&t, i, &Keys::default()).map(|v| v["fonti"].to_string()).unwrap_or_else(|e| e.msg.to_string()));
    }
    for (l, q) in [("fr", "camus peste"), ("de", "frisch homo faber")] {
        println!("{l} {}", by_text(&t, q, &Keys { lingua: l.into(), ..Default::default() }).map(|v| v["items"].to_string().chars().take(300).collect()).unwrap_or_else(|e| e.msg.to_string()));
    }
    let k = Keys { lingua: "it".into(), ..Default::default() };
    for c in ["074646493526", "5099749534728"] {
        println!("{c} {}", items::by_code(&t, c, &k).map(|v| v.to_string().chars().take(900).collect()).unwrap_or_else(|e| e.msg.to_string()));
    }
    for (kind, q) in [("disco", "pink floyd animals"), ("dvd", "la dolce vita")] {
        let v = items::search(&t, kind, q, &k).unwrap();
        println!("{kind} {}", v["items"].to_string().chars().take(700).collect::<String>());
        println!("{}", items::by_ref(&t, v["items"][0]["rif"].as_str().unwrap(), &k).map(|v| v.to_string().chars().take(1500).collect()).unwrap_or_else(|e| e.msg.to_string()));
    }
}
