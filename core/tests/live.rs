//! The real catalogues, asked one by one: they change without a word. Run every week, not with the others.
//! cargo test -p pinakes-core --test live -- --ignored
use pinakes_core::{items, scrape::{self, Fetch, Keys, Web}};

#[test]
#[ignore = "asks the network"]
fn every_source_still_answers() {
    let (web, k) = (Web::new(), Keys::default());
    let book = |n: &str| match n { "SBN" => "9788806219352", "BnF" => "9782070360024", "DNB" => "9783518366721", "Libris" => "9789129688313", "BIBSYS" => "9788205389823", "Library of Congress" => "9780140449136", _ => "9780261103252" };
    let has = |r: Result<bool, String>| match r { Ok(true) => Ok(()), Ok(false) => Err("no title".to_string()), Err(e) => Err(e) };
    type Ask<'a> = Box<dyn Fn() -> Result<(), String> + 'a>;
    let mut asks: Vec<(String, Ask)> = vec![];
    for n in scrape::catalogues() {
        let (web, k) = (&web, &k);
        asks.push((n.into(), Box::new(move || has(scrape::ask(web, n, book(n), k).map(|b| b.is_some_and(|b| b.contains_key("titolo")))))));
    }
    for (n, kind, q) in [("MusicBrainz", "disco", "pink floyd animals"), ("Wikidata", "dvd", "la dolce vita")] {
        let (web, k) = (&web, &k);
        asks.push((n.into(), Box::new(move || has(items::search(web, kind, q, k).map(|v| v["items"].as_array().is_some_and(|i| i.iter().any(|x| x["rif"].as_str().is_some_and(|r| r.starts_with(&n.to_lowercase()))))).map_err(|e| e.msg)))));
    }
    asks.push(("Deezer".into(), Box::new(|| has(web.get("https://api.deezer.com/search/album?q=animals&limit=1", None).map(|p| p.status == 200 && String::from_utf8_lossy(&p.bytes).contains("\"title\""))))));
    let mut wrong: Vec<String> = vec![];
    for round in 0..2 {
        let again: Vec<_> = asks.iter().filter(|(n, _)| round == 0 || wrong.iter().any(|w| w.starts_with(n.as_str()))).filter_map(|(n, f)| f().err().map(|e| format!("{n}: {e}"))).collect();
        wrong = again;
        if wrong.is_empty() { return; }
        // busy for a moment is not gone
        if round == 0 { std::thread::sleep(std::time::Duration::from_secs(20)); }
    }
    panic!("{}", wrong.join("\n"));
}
