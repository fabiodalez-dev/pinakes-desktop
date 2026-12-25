//! Votes by halves: given, filtered, imported and exported.
mod common;
use common::*;
use serde_json::{json, Value};

fn import(l: &Lib, f: &str) { assert_eq!(l.send("/api/import?esegui=1", f.as_bytes()).0, 200); }
fn vote(l: &Lib, title: &str) -> Value {
    l.get("/api/books?per=200")["items"].as_array().unwrap().iter().find(|b| b["titolo"] == title).unwrap_or_else(|| panic!("{title}"))["rating"].clone()
}

#[test]
fn a_vote_goes_by_halves_and_a_whole_one_stays_whole() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Mezze", "rating": 4 }));
    let at = format!("/api/books/{id}");
    assert_eq!(l.get(&at)["rating"], 4);
    for (given, kept) in [(json!(4.5), json!(4.5)), (json!("3,5"), json!(3.5)), (json!(0.5), json!(0.5)), (json!("5"), json!(5)), (json!(2.0), json!(2)), (json!(0), Value::Null)] {
        assert_eq!(l.put(&at, json!({ "rating": given }))["rating"], kept, "{given}");
    }
    for wrong in [json!(4.3), json!(5.5), json!(-0.5), json!("bello"), json!(0.25), json!([4])] {
        assert_eq!(l.no("PUT", &at, json!({ "rating": wrong })).0, 422, "{wrong}");
    }
    l.post(&format!("{at}/readings"), json!({ "fine": "2026-01-02", "voto": 3.5 }));
    assert_eq!(l.get(&at)["rating"], 3.5);
    assert_eq!(l.get(&format!("{at}/diary"))["letture"][0]["voto"], 3.5);
    assert_eq!(l.no("POST", &format!("{at}/readings"), json!({ "fine": "2026-01-03", "voto": 3.2 })).0, 422);
    // the vote changed on the item is the one of its last reading
    l.put(&at, json!({ "rating": 1.5 }));
    assert_eq!(l.get(&format!("{at}/diary"))["letture"][0]["voto"], 1.5);
}

#[test]
fn the_least_vote_of_a_search_goes_by_halves() {
    let l = lib();
    for (t, v) in [("A", 4.0), ("B", 4.5), ("C", 5.0), ("D", 0.5)] { l.book(json!({ "titolo": t, "rating": v })); }
    assert_eq!(l.titles("/api/books?voto=4.5&sort=voto&dir=desc"), ["C", "B"]);
    assert_eq!(l.titles("/api/books?voto=0.5&sort=voto"), ["D", "A", "B", "C"]);
    assert_eq!(l.no("GET", "/api/books?voto=tanto", Value::Null).0, 422);
}

#[test]
fn the_files_of_the_others_bring_their_halves() {
    let l = lib();
    import(&l, "Title,Authors,ISBN/UID,Format,Read Status,Star Rating\nStory,Uno,,paperback,read,4.25\nQuarto,Due,,paperback,read,3.5\nNiente,Tre,,paperback,read,\n");
    assert_eq!((vote(&l, "Story"), vote(&l, "Quarto"), vote(&l, "Niente")), (json!(4.5), json!(3.5), Value::Null));
    import(&l, "Book Id\tTitle\tPrimary Author\tRating\tMedia\tCollections\n1\tCosa\tQuattro\t2.5\tPaperback\tYour library\n");
    assert_eq!(vote(&l, "Cosa"), 2.5);
    import(&l, "Title,Author,My Rating,Date Read,Exclusive Shelf\nBuono,Cinque,4,2022/05/06,read\n");
    assert_eq!(vote(&l, "Buono"), 4);
}

#[test]
fn what_goes_out_keeps_the_halves_except_for_the_web() {
    let l = lib();
    for (t, v) in [("Quasi", 4.5), ("Poco", 0.5), ("Tre", 3.0)] { l.book(json!({ "titolo": t, "rating": v, "autori": [{ "nome": "Ada" }] })); }
    let lt = String::from_utf8(l.file("/api/export?formato=librarything")).unwrap();
    let col = |s: &str, title: &str| { let row = s.lines().find(|x| x.contains(title)).unwrap(); row.split('\t').nth(10).unwrap().to_string() };
    assert_eq!([col(&lt, "Quasi"), col(&lt, "Poco"), col(&lt, "Tre")], ["4.5", "0.5", "3"]);
    // the web cuts: half a star would become none, and is made one
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(l.file("/api/export?formato=web"))).unwrap();
    let mut web = String::new();
    std::io::Read::read_to_string(&mut z.by_name("1-librarything.tsv").unwrap(), &mut web).unwrap();
    assert_eq!([col(&web, "Quasi"), col(&web, "Poco"), col(&web, "Tre")], ["4", "1", "3"]);
    // the complete sheet read by another library says the same
    let (sheet, other) = (l.file("/api/export?formato=completo"), lib());
    other.send("/api/import?esegui=1", &sheet);
    assert_eq!((vote(&other, "Quasi"), vote(&other, "Poco"), vote(&other, "Tre")), (json!(4.5), json!(0.5), json!(3)));
}
