//! The history of an item: what each road writes in it, and one field or a whole operation put back.
mod common;
use common::*;
use pinakes_core::readers;
use serde_json::{json, Value};

fn at(id: i64) -> String { format!("/api/books/{id}") }
fn history(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}/history")) }
fn rows(l: &Lib, id: i64) -> Vec<Value> { history(l, id)["items"].as_array().unwrap().iter().flat_map(|g| g["campi"].as_array().unwrap().clone()).collect() }
/// The operations of an item, the newest first: where each came from, and what it changed as "field: before → after".
fn told(l: &Lib, id: i64) -> Vec<(String, Vec<String>)> {
    let word = |v: &Value| v.as_str().unwrap_or("∅").replace('\n', " | ").replace('\t', " / ");
    history(l, id)["items"].as_array().unwrap().iter().map(|g| (g["fonte"].as_str().unwrap().to_string(), g["campi"].as_array().unwrap().iter().map(|r| format!("{}: {} → {}", r["campo"].as_str().unwrap(), word(&r["prima"]), word(&r["dopo"]))).collect())).collect()
}
fn op(source: &str, fields: &[&str]) -> (String, Vec<String>) { (source.into(), fields.iter().map(|f| f.to_string()).collect()) }
/// The newest row of a field.
fn row(l: &Lib, id: i64, field: &str) -> Value { rows(l, id).into_iter().find(|r| r["campo"] == field).unwrap_or_else(|| panic!("no row for {field}")) }
fn back(l: &Lib, id: i64, row: &Value, b: Value) -> (u16, Value) { l.call("POST", &format!("/api/books/{id}/history/{}/restore", row["id"]), b) }
fn all_back(l: &Lib, id: i64, group: &Value, b: Value) -> (u16, Value) { l.call("POST", &format!("/api/books/{id}/history/group/{group}/restore"), b) }
fn count(l: &Lib) -> i64 { l.0.db().query_row("SELECT count(*) FROM storia", [], |r| r.get(0)).unwrap() }

#[test]
fn a_save_writes_one_row_for_each_field_it_changed() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" }))["id"].clone();
    let up = l.post("/api/genres", json!({ "nome": "Narrativa" }))["id"].clone();
    let genre = l.post("/api/genres", json!({ "nome": "Romanzo", "parent_id": up }))["id"].clone();
    let field = l.post("/api/fields", json!({ "nome": "Dentellatura", "tipo": "numero" }))["id"].clone();
    let id = l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "anno_pubblicazione": 1980, "collana": "Oscar", "numero_serie": "3" }));
    // the first values of a new item are not a change
    assert_eq!(history(&l, id), json!({ "total": 0, "page": 1, "per": 20, "items": [] }));
    // nor is what is of the person, what is counted, and what is said again as it was
    let r = l.put(&at(id), json!({ "titolo": "Il nome della rosa", "editori": ["Bompiani"], "stato_lettura": "letto", "rating": 4, "review": "Bello", "private_comment": "Mio", "preferito": 1, "copie_totali": 2, "pagina_corrente": 10 }));
    assert!(r.get("gruppo").is_none() && count(&l) == 0, "{r}");
    let r = l.put(&at(id), json!({ "editori": ["Giulio Einaudi editore", "Bompiani"], "autori": [{ "nome": "Umberto Eco" }, { "nome": "Anna Rossi", "ruolo": "traduttore" }], "anno_pubblicazione": 1981, "genere_id": genre, "posizione_id": shelf,
        "collana": "Tascabili", "numero_serie": "", "altre_collane": [{ "nome": "Oscar", "numero_serie": "3" }], "extra": { "legatura": "Brossura" }, "identificatori": { "goodreads": "119073" }, "tag": ["Gialli", "Medioevo"], "campi": { field.to_string(): 14 },
        "firmata": 1, "prezzo": "12,50", "descrizione": "Un’abbazia, sette giorni.", "rating": 5 }));
    let place = l.get(&at(id))["posizione"].as_str().unwrap().to_string();
    assert_eq!(told(&l, id), [op("mano", &["autori: Umberto Eco → Umberto Eco | Anna Rossi / traduttore", "editori: Bompiani → Giulio Einaudi editore | Bompiani", "anno_pubblicazione: 1980 → 1981", "collana: Oscar → Tascabili", "numero_serie: 3 → ∅",
        "altre_collane: ∅ → Oscar / 3", "genere: ∅ → Narrativa › Romanzo", "descrizione: ∅ → Un’abbazia, sette giorni.", "tag: ∅ → Gialli | Medioevo", &format!("posizione: ∅ → {place}"), "prezzo: ∅ → 12.5", "firmata: ∅ → 1", "extra.legatura: ∅ → Brossura",
        "identificatori.goodreads: ∅ → 119073", "campo:Dentellatura: ∅ → 14"])]);
    // the answer names the operation, and the history says when it was and that nobody of the house did it
    let h = history(&l, id);
    assert!(r["gruppo"].is_i64() && r["gruppo"] == h["items"][0]["gruppo"] && h["total"] == 1 && h["items"][0]["lettore"].is_null(), "{h}");
    assert!(chrono::NaiveDateTime::parse_from_str(h["items"][0]["quando"].as_str().unwrap(), "%Y-%m-%d %H:%M:%S").is_ok(), "{h}");
    // each of them comes back as it was: the names find again what they named
    let g = r["gruppo"].clone();
    let (s, v) = all_back(&l, id, &g, Value::Null);
    assert!(s == 200 && v["ripristinati"] == 15, "{v}");
    let b = l.get(&at(id));
    assert!(b["editori"] == json!([{ "id": b["editori"][0]["id"], "nome": "Bompiani" }]) && b["autori"].as_array().unwrap().len() == 1 && b["anno_pubblicazione"] == 1980 && b["genere_id"].is_null() && b["posizione_id"].is_null() && b["collana"] == "Oscar" && b["numero_serie"] == "3", "{b}");
    assert!(b["altre_collane"] == json!([]) && b["extra"] == json!({}) && b["identificatori"] == json!({}) && b["tag"] == json!([]) && b["campi"] == json!({}) && b["firmata"] == 0 && b["prezzo"].is_null() && b["descrizione"].is_null(), "{b}");
    // not what the history does not tell
    assert!(b["rating"] == 5 && b["copie_totali"] == 2 && b["stato_lettura"] == "letto", "{b}");
    // and back again, from what the restore wrote
    let again = v["gruppo"].clone();
    assert_eq!(told(&l, id)[0].0, "ripristino");
    assert_eq!(all_back(&l, id, &again, Value::Null).1["ripristinati"], 15);
    let b = l.get(&at(id));
    assert!(b["editori"][0]["nome"] == "Giulio Einaudi editore" && b["editori"][1]["nome"] == "Bompiani" && b["autori"][1]["ruolo"] == "traduttore" && b["genere_id"] == genre && b["posizione_id"] == shelf && b["collana"] == "Tascabili" && b["numero_serie"].is_null(), "{b}");
    assert!(b["altre_collane"][0]["nome"] == "Oscar" && b["altre_collane"][0]["numero_serie"] == "3" && b["extra"]["legatura"] == "Brossura" && b["identificatori"]["goodreads"] == "119073" && b["tag"].as_array().unwrap().len() == 2 && b["campi"][field.to_string()] == 14 && b["firmata"] == 1 && b["prezzo"] == 12.5, "{b}");
}

#[test]
fn one_field_is_put_back_and_that_is_written_too() {
    let l = lib();
    let (id, other) = (l.book(json!({ "titolo": "Il nome della rosa", "editori": ["Bompiani"], "anno_pubblicazione": 1980, "edizione": "Prima" })), l.book(json!({ "titolo": "Altro" })));
    l.put(&at(id), json!({ "editori": ["Fabbri"], "anno_pubblicazione": 1996, "edizione": "" }));
    let (house, edition) = (row(&l, id, "editori"), row(&l, id, "edizione"));
    let (s, v) = back(&l, id, &house, Value::Null);
    assert!(s == 200 && v["ripristinati"] == 1, "{v}");
    let b = l.get(&at(id));
    assert!(b["editori"][0]["nome"] == "Bompiani" && b["anno_pubblicazione"] == 1996 && b["edizione"].is_null(), "{b}");
    assert_eq!(told(&l, id)[0], op("ripristino", &["editori: Fabbri → Bompiani"]));
    assert_eq!(v["gruppo"], history(&l, id)["items"][0]["gruppo"]);
    // what had been emptied is there again
    assert_eq!(back(&l, id, &edition, Value::Null).0, 200);
    assert_eq!(l.get(&at(id))["edizione"], "Prima");
    // asked twice, the second time there is nothing left to do
    let n = count(&l);
    let (s, v) = back(&l, id, &house, Value::Null);
    assert!(s == 200 && v["ripristinati"] == 0 && v.get("gruppo").is_none() && count(&l) == n, "{v}");
    // the restore is taken back as anything else is
    let undo = row(&l, id, "editori");
    assert!(undo["id"] != house["id"] && back(&l, id, &undo, Value::Null).0 == 200);
    assert_eq!(l.get(&at(id))["editori"][0]["nome"], "Fabbri");
    // a row is of its item, and of this library
    assert_eq!([back(&l, other, &house, Value::Null).0, back(&l, id, &json!({ "id": 9999 }), Value::Null).0, back(&l, 9999, &house, Value::Null).0], [404; 3]);
    assert_eq!(l.call("GET", "/api/books/9999/history", Value::Null).0, 404);
}

#[test]
fn a_field_changed_again_is_put_back_only_when_asked_to_go_on() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Edizioni", "edizione": "Prima" }));
    l.put(&at(id), json!({ "edizione": "Seconda" }));
    let first = row(&l, id, "edizione");
    l.put(&at(id), json!({ "edizione": "Terza" }));
    // the history itself says which rows are no longer the last word
    let seen = rows(&l, id);
    assert!(seen[0].get("ora").is_none() && seen[1]["ora"] == "Terza" && seen[1]["id"] == first["id"], "{seen:?}");
    let n = count(&l);
    let (s, v) = back(&l, id, &first, Value::Null);
    assert_eq!((s, &v["data"]["cambiati"]), (409, &json!([{ "id": first["id"], "libro_id": id, "campo": "edizione", "ora": "Terza" }])), "{v}");
    assert!(l.get(&at(id))["edizione"] == "Terza" && count(&l) == n);
    assert_eq!(back(&l, id, &first, json!({ "comunque": true })).0, 200);
    assert_eq!(l.get(&at(id))["edizione"], "Prima");
    assert_eq!(told(&l, id)[0], op("ripristino", &["edizione: Terza → Prima"]));
    // a change that wrote nothing in the history is seen all the same: the item is looked at, not the rows
    l.0.db().execute("UPDATE libri SET edizione = NULL WHERE id = ?", [id]).unwrap();
    let last = row(&l, id, "edizione");
    let (s, v) = back(&l, id, &last, Value::Null);
    assert!(s == 409 && v["data"]["cambiati"][0]["ora"].is_null() && v["data"]["cambiati"][0]["campo"] == "edizione", "{v}");
}

#[test]
fn a_whole_operation_is_put_back_or_nothing_of_it() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" }))["id"].clone();
    let id = l.book(json!({ "titolo": "Prima", "isbn13": "9788807900389", "edizione": "Prima", "posizione_id": shelf, "editori": ["Uno"] }));
    let r = l.put(&at(id), json!({ "titolo": "Dopo", "isbn13": "", "edizione": "Seconda", "posizione_id": null, "editori": ["Due"], "rating": 3 }));
    let g = r["gruppo"].clone();
    assert_eq!(told(&l, id), [op("mano", &["titolo: Prima → Dopo", "editori: Uno → Due", "edizione: Prima → Seconda", "isbn13: 9788807900389 → ∅", "isbn10: 8807900386 → ∅", &format!("posizione: {} → ∅", l.get(&format!("/api/shelves/{shelf}"))["percorso"].as_str().unwrap())])]);
    // another item has that code now: this one cannot have it back, and so nothing else comes back either
    let other = l.book(json!({ "titolo": "Altro", "isbn13": "9788807900389" }));
    let n = count(&l);
    let (s, v) = all_back(&l, id, &g, Value::Null);
    assert!(s == 409 && v["data"]["cambiati"].is_null(), "{v}");
    let b = l.get(&at(id));
    assert!(b["titolo"] == "Dopo" && b["edizione"] == "Seconda" && b["editori"][0]["nome"] == "Due" && b["posizione_id"].is_null() && count(&l) == n, "{b}");
    l.del(&at(other));
    // one field changed again holds all of them, until it is said to go on
    l.put(&at(id), json!({ "edizione": "Terza" }));
    let (s, v) = all_back(&l, id, &g, Value::Null);
    assert!(s == 409 && v["data"]["cambiati"].as_array().unwrap().len() == 1 && v["data"]["cambiati"][0]["campo"] == "edizione" && v["data"]["cambiati"][0]["ora"] == "Terza", "{v}");
    assert_eq!(l.get(&at(id))["titolo"], "Dopo");
    let (s, v) = all_back(&l, id, &g, json!({ "comunque": true }));
    assert!(s == 200 && v["ripristinati"] == 6, "{v}");
    let b = l.get(&at(id));
    assert!(b["titolo"] == "Prima" && b["isbn13"] == "9788807900389" && b["isbn10"] == "8807900386" && b["edizione"] == "Prima" && b["editori"][0]["nome"] == "Uno" && b["posizione_id"] == shelf && b["rating"] == 3, "{b}");
    assert_eq!(told(&l, id)[0].1.len(), 6);
    // of another item, or of no item, there is no such operation
    assert_eq!([all_back(&l, other, &g, Value::Null).0, all_back(&l, id, &json!(1), Value::Null).0], [404; 2]);
    // a place that is no longer there is not made again
    let r = l.put(&at(id), json!({ "posizione_id": null, "edizione": "Quarta" }));
    for p in l.get("/api/shelves")["items"].as_array().unwrap().iter().rev() { l.del(&format!("/api/shelves/{}", p["id"])); }
    let (s, v) = all_back(&l, id, &r["gruppo"], Value::Null);
    assert!(s == 410 && v["error"] == "Quello che c’era prima non esiste più." && v["data"]["campo"] == "posizione", "{v}");
    assert_eq!(l.get(&at(id))["edizione"], "Quarta");
    assert_eq!(l.get("/api/shelves")["items"], json!([]));
}

#[test]
fn every_road_says_where_the_change_came_from() {
    let l = lib();
    // the catalogues, asked to complete an item
    let id = l.book(json!({ "titolo": "Il mio titolo", "isbn13": "9788807900389", "numero_pagine": 1 }));
    let r = l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let h = history(&l, id);
    let source = h["items"][0]["fonte"].as_str().unwrap();
    assert!(h["total"] == 1 && source.starts_with("catalogo:") && source.len() > "catalogo:".len() && r["gruppo"] == h["items"][0]["gruppo"], "{h}");
    let fields: Vec<&str> = h["items"][0]["campi"].as_array().unwrap().iter().map(|r| r["campo"].as_str().unwrap()).collect();
    assert!(fields.contains(&"editori") && fields.contains(&"anno_pubblicazione") && !fields.contains(&"titolo") && !fields.contains(&"numero_pagine"), "{fields:?}");
    // undone as one thing
    assert_eq!(all_back(&l, id, &r["gruppo"], Value::Null).0, 200);
    let b = l.get(&at(id));
    assert!(b["editori"] == json!([]) && b["anno_pubblicazione"].is_null() && b["titolo"] == "Il mio titolo", "{b}");
    // what was chosen in the comparison with the catalogues, which says where it found it; a name is a few words and no more
    let r = l.put(&at(id), json!({ "edizione": "Seconda", "fonti": ["SBN", " Open  Library ", "", 7, "x".repeat(200)] }));
    assert_eq!(told(&l, id)[0], op(&format!("catalogo:SBN, Open Library, {}", "x".repeat(60)), &["edizione: ∅ → Seconda"]));
    assert_eq!(r["gruppo"], history(&l, id)["items"][0]["gruppo"]);
    // a description found by itself
    let r = l.put(&format!("/api/books/{id}/description"), json!({ "descrizione": "Trovata fuori.", "precedente": null, "fonte": "Wikipedia" }));
    assert_eq!(told(&l, id)[0], op("catalogo:Wikipedia", &["descrizione: ∅ → Trovata fuori."]));
    assert_eq!(r["gruppo"], history(&l, id)["items"][0]["gruppo"]);
    // the tags changed from the page
    l.put(&format!("/api/books/{id}/tags"), json!({ "tag": ["Rari"] }));
    assert_eq!(told(&l, id)[0], op("mano", &["tag: ∅ → Rari"]));
    // «completa la biblioteca», one item at a time
    let gap = l.book(json!({ "titolo": "Se questo è un uomo", "isbn13": "9788806219352" }));
    let r = l.post(&format!("/api/books/{gap}/fill-media"), json!({ "profilo": l.get("/api/books/missing-media")["profilo"], "descrizione": true, "copertina": false }));
    assert_eq!(r["descrizione"], true, "{r}");
    let h = history(&l, gap);
    assert!(h["items"][0]["fonte"] == format!("catalogo:{}", r["fonte_descrizione"].as_str().unwrap()) && h["items"][0]["campi"][0]["campo"] == "descrizione" && h["items"][0]["campi"].as_array().unwrap().len() == 1 && r["gruppo"] == h["items"][0]["gruppo"], "{h} {r}");
}

#[test]
fn a_replace_is_one_operation_and_its_preview_is_none() {
    let l = lib();
    let ids = [l.book(json!({ "titolo": "La rosa bianca" })), l.book(json!({ "titolo": "Il nome della rosa" })), l.book(json!({ "titolo": "Baudolino" }))];
    let what = json!({ "campo": "titolo", "cerca": "rosa", "metti": "viola" });
    let mut dry = what.clone(); dry["prova"] = json!(1);
    let r = l.post("/api/books/replace", dry);
    assert!(r["cambiati"].as_array().unwrap().len() == 2 && r.get("gruppo").is_none() && count(&l) == 0, "{r}");
    let r = l.post("/api/books/replace", what);
    assert_eq!([told(&l, ids[0]), told(&l, ids[1]), told(&l, ids[2])], [vec![op("sostituzione", &["titolo: La rosa bianca → La viola bianca"])], vec![op("sostituzione", &["titolo: Il nome della rosa → Il nome della viola"])], vec![]]);
    assert!(r["gruppo"].is_i64() && r["gruppo"] == history(&l, ids[0])["items"][0]["gruppo"] && r["gruppo"] == history(&l, ids[1])["items"][0]["gruppo"], "{r}");
    // one call takes all of it back, whatever the items; one of them changed again holds it
    l.put(&at(ids[1]), json!({ "titolo": "Il nome" }));
    let whole = format!("/api/books/history/group/{}/restore", r["gruppo"]);
    let (s, v) = l.call("POST", &whole, Value::Null);
    assert!(s == 409 && v["data"]["cambiati"][0]["libro_id"] == ids[1] && l.get(&at(ids[0]))["titolo"] == "La viola bianca", "{v}");
    l.put(&at(ids[1]), json!({ "titolo": "Il nome della viola" }));
    assert_eq!(l.post(&whole, Value::Null)["ripristinati"], 2);
    assert_eq!([l.get(&at(ids[0]))["titolo"].clone(), l.get(&at(ids[1]))["titolo"].clone()], ["La rosa bianca", "Il nome della rosa"]);
    assert_eq!(told(&l, ids[0])[0], op("ripristino", &["titolo: La viola bianca → La rosa bianca"]));
    // what is of the person is not told, and so a replace there has no number to be undone by
    l.put(&at(ids[2]), json!({ "private_comment": "Da rileggere" }));
    let r = l.post("/api/books/replace", json!({ "campo": "private_comment", "cerca": "rileggere", "metti": "regalare" }));
    assert!(r["cambiati"].as_array().unwrap().len() == 1 && r.get("gruppo").is_none() && told(&l, ids[2]).is_empty(), "{r}");
}

#[test]
fn an_import_and_a_merge_are_told_for_the_items_that_were_there() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Vecchio titolo", "isbn13": "9780306406157", "editori": ["Prima"], "numero_pagine": 100 }));
    let f = "isbn13;titolo;editore;numero_pagine;tag\n9780306406157;Nuovo titolo;Seconda;100;Rari\n;Mai visto;Terza;5;\n";
    // looking at what would change changes nothing
    assert_eq!(l.send("/api/import", f.as_bytes()).1["aggiornati"], 1);
    assert_eq!(count(&l), 0);
    let r = l.send("/api/import?esegui=1", f.as_bytes()).1;
    assert_eq!((&r["nuovi"], &r["aggiornati"]), (&json!(1), &json!(1)), "{r}");
    assert_eq!(told(&l, id), [op("importazione", &["titolo: Vecchio titolo → Nuovo titolo", "editori: Prima → Seconda", "tag: ∅ → Rari"])]);
    // the one that has just come in has no history
    assert_eq!(count(&l), 3);
    // of two that become one, what the one that stays takes from the other
    let (one, two) = (l.book(json!({ "titolo": "Baudolino", "autori": [{ "nome": "Umberto Eco" }] })), l.book(json!({ "titolo": "Baudolino", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "numero_pagine": 528, "extra": { "legatura": "Rilegato" } })));
    l.post("/api/books/merge", json!({ "tieni": one, "altri": [two] }));
    assert_eq!(told(&l, one), [op("fusione", &["editori: ∅ → Bompiani", "numero_pagine: ∅ → 528", "extra.legatura: ∅ → Rilegato"])]);
}

#[test]
fn a_cover_comes_back_while_its_file_is_there() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Con la copertina" }));
    let put = || l.send(&format!("/api/books/{id}/cover"), PNG).1;
    let name = |v: &Value| v["copertina"].as_str().unwrap().to_string();
    let first = name(&put());
    assert_eq!(told(&l, id), [op("mano", &[&format!("copertina: ∅ → {first}")])]);
    // a copy of the library names the picture: its file outlives the one that takes its place
    l.send("/api/import?esegui=1", b"titolo\nTre\n");
    let r = put();
    let second = name(&r);
    assert!(l.1.join("copertine").join(&first).is_file() && r["gruppo"] == history(&l, id)["items"][0]["gruppo"]);
    let (s, v) = all_back(&l, id, &r["gruppo"], Value::Null);
    assert!(s == 200 && name(&l.get(&at(id))) == first, "{v}");
    assert_eq!(told(&l, id)[0], op("ripristino", &[&format!("copertina: {second} → {first}")]));
    // the one put aside by a restore waits, as one taken away by hand does: the restore can be taken back
    assert!(l.1.join("copertine").join(&second).is_file());
    assert_eq!(all_back(&l, id, &v["gruppo"], Value::Null).0, 200);
    assert_eq!(name(&l.get(&at(id))), second);
    // taken away, and back
    l.del(&format!("/api/books/{id}/cover?tieni=1"));
    assert_eq!(told(&l, id)[0], op("mano", &[&format!("copertina: {second} → ∅")]));
    assert_eq!(back(&l, id, &row(&l, id, "copertina"), Value::Null).0, 200);
    assert_eq!(name(&l.get(&at(id))), second);
    // a picture no copy names goes when another takes its place: the history remembers its name and says that it is gone
    let (third, fourth) = (name(&put()), name(&put()));
    assert!(!l.1.join("copertine").join(&third).exists());
    let (s, v) = back(&l, id, &row(&l, id, "copertina"), Value::Null);
    assert!(s == 410 && v["error"] == "La copertina non c'è più.", "{v}");
    assert_eq!(name(&l.get(&at(id))), fourth);
    // and with it nothing of the operation it was part of
    let r = l.put(&at(id), json!({ "edizione": "Seconda" }));
    l.0.db().execute("UPDATE storia SET gruppo = ? WHERE campo = 'copertina' AND dopo = ?", rusqlite::params![r["gruppo"].as_i64(), fourth]).unwrap();
    assert_eq!(all_back(&l, id, &r["gruppo"], Value::Null).0, 410);
    assert_eq!(l.get(&at(id))["edizione"], "Seconda");
}

#[test]
fn an_item_keeps_its_newest_rows_and_a_long_text_whole() {
    let l = lib();
    let (id, other) = (l.book(json!({ "titolo": "Molte volte" })), l.book(json!({ "titolo": "Una volta" })));
    l.put(&at(other), json!({ "edizione": "Sua" }));
    let long = "Una riga di descrizione.\n".repeat(4000);
    l.put(&at(id), json!({ "descrizione": long }));
    for n in 0..160 { l.put(&at(id), json!({ "edizione": format!("E{n}"), "formato": format!("F{n}") })); }
    let c = l.0.db();
    let (n, oldest): (i64, String) = c.query_row("SELECT count(*), (SELECT dopo FROM storia WHERE libro_id = ?1 ORDER BY id LIMIT 1) FROM storia WHERE libro_id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((n, oldest.as_str()), (300, "E10"), "321 were written");
    assert_eq!(c.query_row("SELECT count(*) FROM storia WHERE libro_id = ?", [other], |r| r.get::<_, i64>(0)).unwrap(), 1, "those of another item are its own");
    drop(c);
    // the pages go back to the oldest that is kept
    let h = l.get(&format!("/api/books/{id}/history?per=7&page=22"));
    assert!(h["total"] == 150 && h["page"] == 22 && h["per"] == 7 && h["items"].as_array().unwrap().len() == 3 && h["items"][2]["campi"][0]["dopo"] == "E10", "{h}");
    assert_eq!(l.get(&format!("/api/books/{id}/history?per=7&page=23"))["items"], json!([]));
    // a long text is kept to its last letter, and comes back so
    l.put(&at(other), json!({ "descrizione": long }));
    l.put(&at(other), json!({ "descrizione": "Corta." }));
    let r = row(&l, other, "descrizione");
    assert_eq!(r["prima"].as_str().map(str::len), Some(long.trim_end().len()));
    assert_eq!(back(&l, other, &r, Value::Null).0, 200);
    assert_eq!(l.get(&at(other))["descrizione"].as_str().map(str::len), Some(long.trim_end().len()));
}

#[test]
fn the_history_says_who_of_the_house_did_it_and_hides_what_is_hidden() {
    let l = lib();
    let (id, kept) = (l.book(json!({ "titolo": "Di tutti" })), l.book(json!({ "titolo": "Dei grandi" })));
    let anna = l.post("/api/readers", json!({ "nome": "Anna", "livello": "presta" }))["id"].as_i64().unwrap();
    l.put(&format!("/api/books/{kept}/hidden"), json!({ "lettori": [anna] }));
    l.put(&at(kept), json!({ "edizione": "Riservata" }));
    l.put("/api/readers/now", json!({ "id": anna }));
    // what is hers alone is not history; what she changes of the item is, with her name
    l.put(&at(id), json!({ "rating": 2, "private_comment": "Di Anna" }));
    assert_eq!(history(&l, id)["total"], 0);
    l.put(&at(id), json!({ "edizione": "Riveduta" }));
    assert_eq!(history(&l, id)["items"][0]["lettore"], "Anna");
    l.put("/api/readers/now", json!({ "id": null }));
    assert_eq!(history(&l, id)["items"][0]["lettore"], "Anna");
    l.put(&at(id), json!({ "edizione": "Terza" }));
    assert!(history(&l, id)["items"][0]["lettore"].is_null());
    // with the eyes of who must not see an item, its history is not there either: the table follows its items by itself
    let seen = |w: readers::Who| { let _as = readers::As::new(w); l.0.db().prepare("SELECT libro_id FROM storia ORDER BY id").unwrap().query_map([], |r| r.get::<_, i64>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>() };
    assert_eq!(seen(readers::Who { id: anna, limited: true, away: true }), [id, id]);
    assert_eq!(seen(readers::OWNER), [kept, id, id]);
    // it is in the whole library as one file, and comes back from it
    let v: Value = serde_json::from_slice(&l.file("/api/export/json")).unwrap();
    assert!(v["tabelle"]["storia"].as_array().unwrap().len() == 3 && v["tabelle"]["storia"][1]["dopo"] == "Riveduta" && v["tabelle"]["storia"][1]["lettore_id"] == anna, "{}", v["tabelle"]["storia"]);
    let new = lib();
    assert_eq!(new.send("/api/import/json?esegui=1", v.to_string().as_bytes()).0, 200);
    assert_eq!(told(&new, id), told(&l, id));
    // not in what is made for Pinakes on the web, nor in a spreadsheet
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(l.file("/api/export?formato=web"))).unwrap();
    for i in 0..z.len() {
        let mut s = String::new();
        if std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut s).is_ok() { assert!(!s.contains("Riveduta") && !s.contains("storia"), "{s}"); }
    }
    assert!(!String::from_utf8_lossy(&l.file("/api/export?formato=completo")).contains("Riveduta"));
    // when the item goes for good, so does its history
    l.del(&at(id)); l.del(&format!("/api/trash/{id}"));
    assert_eq!(count(&l), 1);
}
