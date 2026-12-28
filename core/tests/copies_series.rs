//! The single copies of an item, the collections made by hand, the series and what stands inside them.
mod common;
use common::*;
use serde_json::{json, Value};

fn copies(l: &Lib, b: i64) -> Vec<Value> { l.get(&format!("/api/books/{b}"))["esemplari"].as_array().unwrap().clone() }

#[test]
fn an_item_with_one_copy_stays_as_simple_as_before() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "scaffale": "Grande" }))["id"].as_i64().unwrap();
    let b = l.book(json!({ "titolo": "Uno", "posizione_id": s, "condition_lt": "Buono", "prezzo": "12,50" }));
    let k = copies(&l, b);
    assert_eq!((k.len(), &k[0]["prima"], &k[0]["condizione"], &k[0]["prezzo"], &k[0]["posizione_id"], &k[0]["codice"]), (1, &json!(1), &json!("Buono"), &json!(12.5), &json!(s), &json!(format!("LIB-{b:06}-1"))));
    // written on the copy or on the item, it is the same thing
    l.put(&format!("/api/exemplars/{}", k[0]["id"]), json!({ "condizione": "Rovinato", "posizione_id": null, "stato": "danneggiata", "nota": "Dorso staccato" }));
    let x = l.get(&format!("/api/books/{b}"));
    assert_eq!((&x["condition_lt"], &x["posizione_id"], &x["posizione_progressiva"], &x["esemplari"][0]["stato"]), (&json!("Rovinato"), &Value::Null, &Value::Null, &json!("danneggiata")));
    assert_eq!(l.no("DELETE", &format!("/api/exemplars/{}", k[0]["id"]), Value::Null).0, 409);
    // a wish has none, once bought it has one
    let w = l.book(json!({ "titolo": "Voluto", "is_desiderata": 1 }));
    assert!(copies(&l, w).is_empty() && l.no("POST", &format!("/api/books/{w}/exemplars"), json!({})).0 == 409);
    l.put(&format!("/api/books/{w}"), json!({ "is_desiderata": 0 }));
    assert_eq!(copies(&l, w).len(), 1);
}

#[test]
fn each_copy_has_its_own_place_state_and_code() {
    let l = lib();
    let (s, z) = (l.post("/api/shelves", json!({ "scaffale": "Grande" }))["id"].clone(), l.post("/api/shelves", json!({ "scaffale": "Mare" }))["id"].clone());
    let b = l.book(json!({ "titolo": "Due", "posizione_id": s, "prezzo": 10 }));
    let k = l.post(&format!("/api/books/{b}/exemplars"), json!({ "posizione_id": z, "condizione": "Buono", "proprietario": "Anna", "prezzo": "4,00", "etichetta": " INV 7 " }))["id"].clone();
    let v = copies(&l, b);
    assert_eq!((v.len(), &v[1]["scaffale_"]["scaffale"], &v[1]["proprietario"], &v[1]["etichetta"], &v[1]["numero"]), (2, &json!("Mare"), &json!("Anna"), &json!("INV 7"), &json!(2)));
    // found by its place, by the code written on it and by the one printed here
    for q in [format!("posizione={z}"), format!("posizione={s}"), "q=inv%207".into(), format!("q=LIB-{b:06}-2"), format!("q=lib-{b}")] {
        assert_eq!(l.titles(&format!("/api/books?{q}")), ["Due"], "{q}");
    }
    assert_eq!(l.get(&format!("/api/shelves/{z}"))["libri"], 1);
    assert_eq!(l.get("/api/overview")["posizioni"].as_array().unwrap().len(), 2);
    // worth ten and four; lost, it is no longer counted nor lent
    assert_eq!((&l.get("/api/stats")["totali"]["valore"], &l.get("/api/stats")["totali"]["copie"]), (&json!(14.0), &json!(2)));
    l.put(&format!("/api/exemplars/{k}"), json!({ "stato": "persa" }));
    assert_eq!((&l.get("/api/stats")["totali"]["valore"], &l.get("/api/stats")["totali"]["copie"], &l.get(&format!("/api/books/{b}"))["copie_presenti"]), (&json!(10.0), &json!(1), &json!(1)));
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Bruno" }));
    assert_eq!(l.no("POST", "/api/loans", json!({ "libro_id": b, "persona": "Carla" })).0, 409);
    // codes are of one copy only, and the ones printed here cannot be taken
    let o = l.book(json!({ "titolo": "Altro" }));
    let first = copies(&l, o)[0]["id"].clone();
    for (e, code) in [("inv 7", 409), ("LIB-000001-1", 422), (&"x".repeat(41), 422)] { assert_eq!(l.no("PUT", &format!("/api/exemplars/{first}"), json!({ "etichetta": e })).0, code, "{e}"); }
    for x in [json!({ "stato": "rubata" }), json!({ "posizione_id": 999 }), json!({ "prezzo": "molto" }), json!({ "data_acquisizione": "ieri" })] { assert_eq!(l.no("PUT", &format!("/api/exemplars/{k}"), x.clone()).0, 422, "{x}"); }
}

#[test]
fn a_loan_says_which_copy_left() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Tre", "copie_totali": 3 }));
    let k: Vec<Value> = copies(&l, b).iter().map(|x| x["id"].clone()).collect();
    l.put(&format!("/api/exemplars/{}", k[0]), json!({ "stato": "danneggiata" }));
    // the sound one first, unless another is asked for
    let a = l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna" }))["id"].clone();
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Bruno", "copia_id": k[0] }));
    let who: Vec<Value> = copies(&l, b).iter().map(|x| x["persona"].clone()).collect();
    assert_eq!(who, [json!("Bruno"), json!("Anna"), Value::Null]);
    assert_eq!(l.no("POST", "/api/loans", json!({ "libro_id": b, "persona": "Carla", "copia_id": k[1] })).0, 409);
    l.put(&format!("/api/loans/{a}"), json!({ "copia_id": k[2] }));
    let x = l.get("/api/loans?stato=aperti")["items"].as_array().unwrap().iter().find(|x| x["id"] == a).unwrap().clone();
    assert_eq!((&x["copia"], &x["copie_totali"]), (&json!(3), &json!(3)));
    // the ones that are out stay, whatever the number written in the item
    l.put(&format!("/api/books/{b}"), json!({ "copie_totali": 2 }));
    assert_eq!(copies(&l, b).iter().map(|x| x["numero"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 3]);
    assert_eq!(l.no("DELETE", &format!("/api/exemplars/{}", k[2]), Value::Null).0, 409);
    assert_eq!(l.no("PUT", &format!("/api/exemplars/{}", k[2]), json!({ "stato": "persa" })).0, 409);
}

#[test]
fn when_the_first_copy_goes_the_second_takes_its_place() {
    let l = lib();
    let (s, z) = (l.post("/api/shelves", json!({ "scaffale": "Grande" }))["id"].clone(), l.post("/api/shelves", json!({ "scaffale": "Mare" }))["id"].clone());
    let b = l.book(json!({ "titolo": "Quattro", "posizione_id": s, "condition_lt": "Ottimo", "proprietario": "Io" }));
    l.post(&format!("/api/books/{b}/exemplars"), json!({ "posizione_id": z, "condizione": "Buono" }));
    l.del(&format!("/api/exemplars/{}", copies(&l, b)[0]["id"]));
    let x = l.get(&format!("/api/books/{b}"));
    assert_eq!((&x["copie_totali"], &x["posizione_id"], &x["posizione_progressiva"], &x["condition_lt"], &x["proprietario"]), (&json!(1), &z, &json!(1), &json!("Buono"), &Value::Null));
    assert_eq!((x["esemplari"].as_array().unwrap().len(), &x["esemplari"][0]["prima"], &x["esemplari"][0]["numero"]), (1, &json!(1), &json!(2)));
}

#[test]
fn two_records_of_the_same_item_put_their_copies_together() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "scaffale": "Mare" }))["id"].clone();
    let (a, b) = (l.book(json!({ "titolo": "Doppio", "collana": "Prima" })), l.book(json!({ "titolo": "Doppio", "posizione_id": s, "condition_lt": "Buono", "collana": "Seconda", "numero_serie": "4" })));
    let r = l.post("/api/collections", json!({ "nome": "Mie", "libri": [b] }))["id"].clone();
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna" }));
    l.post("/api/books/merge", json!({ "tieni": a, "altri": [b], "copie": 2 }));
    let x = l.get(&format!("/api/books/{a}"));
    let k = x["esemplari"].as_array().unwrap();
    assert_eq!((k.len(), &k[0]["persona"], &k[1]["persona"], &k[1]["condizione"], &k[1]["posizione_id"]), (2, &Value::Null, &json!("Anna"), &json!("Buono"), &s));
    assert_eq!((&x["altre_collane"][0]["nome"], &x["altre_collane"][0]["numero_serie"], &x["raccolte"][0]["id"]), (&json!("Seconda"), &json!("4"), &r));
    // put back from the bin, the other has a copy again
    l.post(&format!("/api/books/{b}/restore"), json!({}));
    assert_eq!(copies(&l, b).len(), 1);
}

#[test]
fn a_collection_keeps_the_order_one_gives_it() {
    let l = lib();
    let v: Vec<i64> = ["Uno", "Due", "Tre"].iter().map(|t| l.book(json!({ "titolo": t }))).collect();
    let r = l.post("/api/collections", json!({ "nome": "Da portare al mare", "nota": "Leggeri", "libri": [v[0], v[2], 999] }))["id"].clone();
    assert_eq!(l.post(&format!("/api/collections/{r}/books"), json!({ "ids": [v[1], v[0]] }))["aggiunti"], 1);
    let q = format!("/api/books?raccolta={r}&sort=raccolta");
    assert_eq!(l.titles(&q), ["Uno", "Tre", "Due"]);
    l.put(&format!("/api/collections/{r}/order"), json!({ "ids": [v[1], v[0]] }));
    assert_eq!(l.titles(&q), ["Due", "Uno", "Tre"]);
    l.put(&format!("/api/collections/{r}/books/{}", v[1]), json!({ "nota": "Regalo" }));
    assert_eq!(l.get(&format!("/api/collections/{r}"))["note"][v[1].to_string()], "Regalo");
    let o = l.post("/api/collections", json!({ "nome": "Preferiti di sempre" }))["id"].clone();
    l.put(&format!("/api/books/{}/collections", v[2]), json!({ "ids": [o] }));
    assert_eq!(l.titles(&q), ["Due", "Uno"]);
    l.put("/api/collections/order", json!({ "ids": [o, r] }));
    let all = l.get("/api/collections")["items"].clone();
    assert_eq!((&all[0]["nome"], &all[0]["libri"], &all[1]["libri"], all[1]["facce"].as_array().unwrap().len()), (&json!("Preferiti di sempre"), &json!(1), &json!(2), 2));
    assert_eq!(l.get("/api/overview/raccolta")["total"], 2);
    for (n, code) in [("da PORTARE al mare", 409), ("  ", 422)] { assert_eq!(l.no("POST", "/api/collections", json!({ "nome": n })).0, code); }
    // an item in the bin is not shown, and comes back where it was
    l.del(&format!("/api/books/{}", v[1]));
    assert_eq!(l.titles(&q), ["Uno"]);
    l.post(&format!("/api/books/{}/restore", v[1]), json!({}));
    assert_eq!(l.titles(&q), ["Due", "Uno"]);
    l.del(&format!("/api/collections/{r}"));
    assert_eq!(l.get("/api/books")["total"], 3);
}

#[test]
fn series_stand_inside_one_another_and_say_what_is_missing() {
    let l = lib();
    let u = l.post("/api/series", json!({ "nome": "Terra di Mezzo", "tipo": "universo" }))["id"].clone();
    let s = l.post("/api/series", json!({ "nome": "Il Signore degli Anelli", "tipo": "serie", "parent_id": u, "volumi": 5 }))["id"].clone();
    let one = l.book(json!({ "titolo": "La compagnia", "collana": "Il Signore degli Anelli", "numero_serie": "1", "altre_collane": [{ "nome": "Tascabili", "numero_serie": "77" }] }));
    l.book(json!({ "titolo": "Le due torri", "collana": "Il Signore degli Anelli", "numero_serie": "2-3" }));
    l.book(json!({ "titolo": "Il ritorno del re", "collana": "Il Signore degli Anelli", "numero_serie": "4", "is_desiderata": 1 }));
    assert_eq!(l.titles(&format!("/api/books?collana={u}&sort=collana")), ["La compagnia", "Le due torri", "Il ritorno del re"]);
    let x = l.get(&format!("/api/series/{s}/inside"));
    assert_eq!((&x["sopra"][0]["nome"], &x["mancano"], &x["mancano_n"], x["elementi"].as_array().unwrap().len()), (&json!("Terra di Mezzo"), &json!([4, 5]), &json!(2), 3));
    let roots = l.get("/api/series/tree")["items"].clone();
    assert_eq!(roots.as_array().unwrap().iter().map(|x| (x["nome"].as_str().unwrap(), x["libri"].as_i64().unwrap(), x["dentro"].as_i64().unwrap())).collect::<Vec<_>>(), [("Tascabili", 1, 0), ("Terra di Mezzo", 3, 1)]);
    // the second series of an item finds it too, with the number it has there
    let t = roots[0]["id"].clone();
    assert_eq!(l.titles("/api/books?q=tascabili"), ["La compagnia"]);
    l.put(&format!("/api/series/{t}/books/{one}"), json!({ "numero_serie": "78" }));
    assert_eq!(l.get(&format!("/api/books/{one}"))["altre_collane"][0]["numero_serie"], "78");
    // without the first, the second takes its place
    l.del(&format!("/api/series/{s}/books/{one}"));
    let b = l.get(&format!("/api/books/{one}"));
    assert_eq!((&b["collana"], &b["numero_serie"], b["altre_collane"].as_array().unwrap().len()), (&json!("Tascabili"), &json!("78"), 0));
    // never inside itself, not even through a merge
    assert_eq!(l.no("PUT", &format!("/api/series/{u}"), json!({ "parent_id": s })).0, 422);
    for x in [json!({ "tipo": "mucchio" }), json!({ "volumi": 0 }), json!({ "parent_id": 999 })] { assert_eq!(l.no("PUT", &format!("/api/series/{s}"), x.clone()).0, 422, "{x}"); }
    l.post("/api/series/merge", json!({ "tieni": s, "altri": [u] }));
    let x = l.get(&format!("/api/series/{s}/inside"));
    assert!(x["parent_id"].is_null() && x["sopra"].as_array().unwrap().is_empty() && x["dentro"].as_array().unwrap().is_empty(), "{x}");
    assert_eq!(l.get("/api/overview/collana")["items"].as_array().unwrap().len(), 2);
}

#[test]
fn when_the_first_series_is_deleted_the_second_takes_its_place() {
    let l = lib();
    let one = l.book(json!({ "titolo": "La compagnia", "collana": "Il Signore degli Anelli", "numero_serie": "1", "altre_collane": [{ "nome": "Tascabili", "numero_serie": "77" }] }));
    let alone = l.book(json!({ "titolo": "Le due torri", "collana": "Il Signore degli Anelli", "numero_serie": "2" }));
    l.del(&format!("/api/series/{}", l.get(&format!("/api/books/{one}"))["collana_id"]));
    let b = l.get(&format!("/api/books/{one}"));
    assert_eq!((&b["collana"], &b["numero_serie"], b["altre_collane"].as_array().unwrap().len()), (&json!("Tascabili"), &json!("77"), 0));
    assert_eq!(l.titles(&format!("/api/books?collana={}", b["collana_id"])), ["La compagnia"]);
    // with no other series the number goes with the one it was of
    let b = l.get(&format!("/api/books/{alone}"));
    assert!(b["collana"].is_null() && b["numero_serie"].is_null(), "{b}");
}

#[test]
fn each_copy_has_its_own_label() {
    let l = lib();
    let b = l.get(&format!("/api/books/{}", l.book(json!({ "titolo": "Etichette", "isbn13": "9788845292866", "copie_totali": 2 }))));
    let with = |i: usize, e: Value| { let mut x = b.clone(); x["copia"] = b["esemplari"][i].clone(); if !e.is_null() { x["copia"]["etichetta"] = e; } pinakes_core::labels::bars(&x).0 };
    let id = b["id"].as_i64().unwrap();
    assert_eq!([with(0, Value::Null), with(1, Value::Null), with(1, json!("INV-7"))], [format!("LIB-{id:06}-1"), format!("LIB-{id:06}-2"), "INV-7".into()]);
    // alone, it keeps the bars the shop put on it
    let mut one = b.clone(); one["copie_totali"] = json!(1); one["copia"] = b["esemplari"][0].clone();
    assert_eq!(pinakes_core::labels::bars(&one).0, "9788845292866");
}

#[test]
fn the_spreadsheet_of_everything_names_collections_and_other_copies() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Due copie" }));
    l.book(json!({ "titolo": "Una sola" }));
    for n in ["Mare", "Montagna"] { l.post("/api/collections", json!({ "nome": n, "libri": [b] })); }
    l.post(&format!("/api/books/{b}/exemplars"), json!({ "nota": "Prestabile" }));
    let s = String::from_utf8(l.file("/api/export?formato=completo")).unwrap();
    let row = |t: &str| s.lines().find(|r| r.contains(t)).unwrap().to_string();
    assert!(row("Due copie").contains("Mare;Montagna") && row("Due copie").contains("Prestabile"), "{s}");
    assert!(row("Una sola").trim_end().ends_with(";;"), "{s}");
    // the web does not know these columns
    assert!(!String::from_utf8(l.file("/api/export")).unwrap().contains("altre_copie"));
    // and here they are read, not read back
    let (code, v) = l.send("/api/import?nome=a.csv", s.as_bytes());
    assert!(code < 300, "{v}");
    assert_eq!(l.get("/api/collections")["items"].as_array().unwrap().len(), 2);
    assert_eq!(copies(&l, b).len(), 2);
}

#[test]
fn at_home_counts_titles_with_at_least_one_copy_left() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Due", "copie_totali": 2 }));
    l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
    let k = copies(&l, b);
    l.post("/api/loans", json!({ "libro_id": b, "copia_id": k[0]["id"], "persona": "Anna" }));
    assert_eq!(l.titles("/api/books?disponibili=1&prestati=1"), ["Due"]);
    assert_eq!(l.get("/api/overview")["totali"]["disponibili"], 1);
    l.put(&format!("/api/exemplars/{}", k[1]["id"]), json!({ "stato": "persa" }));
    assert_eq!(l.get("/api/overview")["totali"]["disponibili"], 0);
    assert!(l.titles("/api/books?disponibili=1").is_empty());
}

// ---- dynamic collections -----------------------------------------------------

/// Three items on one shelf, two of them still to read, and the collection of what is to read there.
fn to_read() -> (Lib, i64, [i64; 3], i64) {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "scaffale": "Grande" }))["id"].as_i64().unwrap();
    let v = [("Beta", "da_leggere"), ("Alfa", "da_leggere"), ("Gamma", "letto")].map(|(t, st)| l.book(json!({ "titolo": t, "stato_lettura": st, "posizione_id": s, "editori": ["Adelphi"] })));
    let r = l.post("/api/collections", json!({ "nome": "Da leggere in sala", "regole": format!("stato=da_leggere&posizione={s}&sort=titolo") }))["id"].as_i64().unwrap();
    (l, s, v, r)
}
fn one(l: &Lib, r: i64) -> Value { l.get("/api/collections")["items"].as_array().unwrap().iter().find(|x| x["id"] == r).cloned().unwrap() }

#[test]
fn a_dynamic_collection_holds_what_answers_its_rules() {
    let (l, s, [b, a, g], r) = to_read();
    let q = format!("/api/books?raccolta={r}&sort=raccolta");
    // the number next to its name is what opening it shows, in the order its rules ask for
    assert_eq!((one(&l, r)["libri"].clone(), one(&l, r)["dinamica"].clone(), one(&l, r)["facce"].as_array().unwrap().len()), (json!(2), json!(true), 2));
    assert_eq!(l.titles(&q), ["Alfa", "Beta"]);
    assert_eq!(l.get(&format!("/api/collections/{r}"))["regole"], format!("posizione={s}&sort=titolo&stato=da_leggere"));
    // nobody puts an item in or takes it out: reading it does
    l.put(&format!("/api/books/{b}"), json!({ "stato_lettura": "letto" }));
    l.put(&format!("/api/books/{g}"), json!({ "stato_lettura": "da_leggere" }));
    assert_eq!((l.titles(&q), one(&l, r)["libri"].clone()), (vec!["Alfa".to_string(), "Gamma".into()], json!(2)));
    for (m, p, body) in [("POST", format!("/api/collections/{r}/books"), json!({ "ids": [b] })), ("DELETE", format!("/api/collections/{r}/books/{a}"), Value::Null), ("PUT", format!("/api/collections/{r}/order"), json!({ "ids": [g, a] })),
        ("PUT", format!("/api/collections/{r}/books/{a}"), json!({ "nota": "x" })), ("PUT", format!("/api/books/{b}/collections"), json!({ "ids": [r] }))] {
        let (code, said) = l.no(m, &p, body);
        assert_eq!((code, said.contains("dinamica")), (409, true), "{m} {p}: {said}");
    }
    // it is one more filter of the list: with the others, both hold
    assert_eq!(l.titles(&format!("/api/books?raccolta={r}&q=gamma")), ["Gamma"]);
    assert_eq!(l.get(&format!("/api/books?raccolta={r}&stato=letto"))["total"], 0);
    assert_eq!(l.get(&format!("/api/books/ids?raccolta={r}"))["ids"], json!([a, g]));
    // the filters of the area to look at things offer it with its number, and the record of an item names it
    let f = l.get("/api/overview/raccolta");
    assert_eq!((&f["items"][0]["id"], &f["items"][0]["n"], &f["total"]), (&json!(r), &json!(2), &json!(1)));
    assert_eq!(l.get("/api/overview/raccolta?stato=letto")["total"], 0);
    assert_eq!(l.get("/api/overview")["totali"]["in_raccolta"], 2);
    assert_eq!(l.get(&format!("/api/books/{a}"))["raccolte"], json!([{ "id": r, "nome": "Da leggere in sala", "dinamica": true }]));
    assert_eq!(l.get(&format!("/api/books/{b}"))["raccolte"], json!([]));
    // what is in the bin is in no collection
    l.del(&format!("/api/books/{a}"));
    assert_eq!((l.titles(&q), one(&l, r)["libri"].clone()), (vec!["Gamma".to_string()], json!(1)));
}

#[test]
fn the_rules_of_a_dynamic_collection_are_checked_when_they_are_saved() {
    let (l, s, _, r) = to_read();
    let hand = l.post("/api/collections", json!({ "nome": "A mano" }))["id"].as_i64().unwrap();
    for (rule, field) in [("pagina=3", "pagina"), ("stato=letto&page=2", "page"), ("ids=1,2", "ids"), ("cestino=1", "cestino"), ("pubblici=1&stato=letto", "pubblici"), ("sort=titolo", ""), ("", ""), ("desiderata=0&dir=desc", ""),
        ("anno_da=mille", "anno_da"), ("stato=letto&sort=raccolta", "sort"), ("preferiti=0", "preferiti"), ("entrati_da=ieri", "entrati_da"), (&format!("raccolta={r}"), "raccolta"), ("campo_x=1", "campo_x")] {
        let (code, v) = l.call("POST", "/api/collections", json!({ "nome": "Sbagliata", "regole": rule }));
        assert_eq!((code, &v["data"]["field"]), (422, &json!(if ["anno_da", "entrati_da"].contains(&field) { field } else { "regole" })), "{rule}: {v}");
        if !field.is_empty() && v["data"]["field"] == "regole" { assert_eq!(v["data"]["filtro"], field, "{rule}"); }
    }
    assert_eq!(l.get("/api/collections")["items"].as_array().unwrap().len(), 2);
    // a list by hand inside the rules of a dynamic one, yes; and the rules are always written the same way
    let both = l.post("/api/collections", json!({ "nome": "Miste", "regole": format!("?voto=4&raccolta={hand}&q=il+nome&&dir=asc&stato=") }))["id"].as_i64().unwrap();
    assert_eq!(l.get(&format!("/api/collections/{both}"))["regole"], format!("dir=asc&q=il+nome&raccolta={hand}&voto=4"));
    // the rules of one that has them can be changed, itself never named; a list by hand has none to give
    l.put(&format!("/api/collections/{r}"), json!({ "regole": format!("posto={s}&preferiti=1") }));
    assert_eq!((l.get(&format!("/api/collections/{r}"))["regole"].clone(), one(&l, r)["libri"].clone()), (json!(format!("posto={s}&preferiti=1")), json!(0)));
    assert_eq!(l.no("PUT", &format!("/api/collections/{r}"), json!({ "regole": format!("raccolta={r}") })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/collections/{hand}"), json!({ "regole": "stato=letto" })).0, 409);
    assert!(one(&l, hand).get("regole").is_none() && one(&l, hand).get("dinamica").is_none());
    // its name and its note are changed like those of any other
    l.put(&format!("/api/collections/{r}"), json!({ "nome": "In sala", "nota": "Preferiti" }));
    assert_eq!((one(&l, r)["nome"].clone(), one(&l, r)["nota"].clone(), one(&l, r)["dinamica"].clone()), (json!("In sala"), json!("Preferiti"), json!(true)));
}

#[test]
fn a_rule_that_names_something_gone_finds_nothing_and_says_which() {
    let (l, s, _, _) = to_read();
    let e = l.get("/api/publishers")["items"][0]["id"].as_i64().unwrap();
    let f = l.post("/api/fields", json!({ "nome": "Colore", "tipo": "testo" }))["id"].as_i64().unwrap();
    let r = l.post("/api/collections", json!({ "nome": "Adelphi in sala", "regole": format!("editore={e}&posizione={s}") }))["id"].as_i64().unwrap();
    let own = l.post("/api/collections", json!({ "nome": "Blu", "regole": format!("campo_{f}=blu") }))["id"].as_i64().unwrap();
    assert_eq!((one(&l, r)["libri"].clone(), l.get(&format!("/api/collections/{r}"))["rotte"].clone()), (json!(3), json!([])));
    for b in l.get("/api/books")["items"].as_array().unwrap() { l.put(&format!("/api/books/{}", b["id"]), json!({ "editori": [], "posizione_id": null })); }
    l.del(&format!("/api/publishers/{e}"));
    l.del(&format!("/api/shelves/{s}"));
    l.del(&format!("/api/fields/{f}"));
    assert_eq!(l.get(&format!("/api/collections/{r}"))["rotte"], json!(["editore", "posizione"]));
    assert_eq!(l.get(&format!("/api/collections/{own}"))["rotte"], json!([format!("campo_{f}")]));
    // the page of the collection and the list of all of them still answer
    assert_eq!((one(&l, r)["libri"].clone(), l.get(&format!("/api/books?raccolta={r}&sort=raccolta"))["total"].clone(), l.get(&format!("/api/books?raccolta={own}"))["total"].clone()), (json!(0), json!(0), json!(0)));
    // and other rules put it right
    l.put(&format!("/api/collections/{r}"), json!({ "regole": "stato=da_leggere" }));
    assert_eq!((one(&l, r)["libri"].clone(), l.get(&format!("/api/collections/{r}"))["rotte"].clone()), (json!(2), json!([])));
}

#[test]
fn a_dynamic_collection_becomes_a_list_by_hand_of_who_is_in_it() {
    let (l, _, [b, a, g], r) = to_read();
    assert_eq!(l.post(&format!("/api/collections/{r}/fix"), json!({}))["libri"], 2);
    let now = one(&l, r);
    assert!(now.get("regole").is_none() && now.get("dinamica").is_none() && now["libri"] == 2, "{now}");
    // who was in it stays, in the order it showed them, whatever becomes of them; and the rest is done by hand again
    l.put(&format!("/api/books/{a}"), json!({ "stato_lettura": "letto" }));
    assert_eq!(l.titles(&format!("/api/books?raccolta={r}&sort=raccolta")), ["Alfa", "Beta"]);
    assert_eq!(l.post(&format!("/api/collections/{r}/books"), json!({ "ids": [g] }))["aggiunti"], 1);
    l.put(&format!("/api/collections/{r}/order"), json!({ "ids": [g, b] }));
    assert_eq!(l.titles(&format!("/api/books?raccolta={r}&sort=raccolta")), ["Gamma", "Beta", "Alfa"]);
    assert_eq!(l.no("POST", &format!("/api/collections/{r}/fix"), json!({})).0, 409);
}

#[test]
fn what_is_written_for_other_programs_tells_who_is_in_a_dynamic_collection_now() {
    let (l, _, [_, a, _], r) = to_read();
    l.post("/api/collections", json!({ "nome": "A mano", "libri": [a] }));
    // the spreadsheet of everything names it next to the lists by hand
    let s = String::from_utf8(l.file("/api/export?formato=completo")).unwrap();
    let row = |t: &str| s.lines().find(|x| x.contains(t)).unwrap().to_string();
    assert!(row("Alfa").contains("A mano;Da leggere in sala") && row("Beta").contains(";Da leggere in sala;") && !row("Gamma").contains("Da leggere"), "{s}");
    // the one for Pinakes web, the printed page and the labels take a collection as a filter: its items of now
    let web = String::from_utf8(l.file(&format!("/api/export?raccolta={r}"))).unwrap();
    assert!(web.contains("Alfa") && web.contains("Beta") && !web.contains("Gamma"), "{web}");
    let page = String::from_utf8(l.file(&format!("/api/export/page?raccolta={r}&sort=raccolta"))).unwrap();
    assert!(page.contains("Alfa") && page.contains("Beta") && !page.contains("Gamma") && page.find("Alfa") < page.find("Beta"));
    // the whole library in one file keeps the rules: read back, the collection finds the same items
    let whole: Value = serde_json::from_slice(&l.file("/api/export/json")).unwrap();
    let other = lib();
    assert_eq!(other.send("/api/import/json?esegui=1", whole.to_string().as_bytes()).0, 200);
    let there = other.get("/api/collections")["items"].as_array().unwrap().iter().find(|x| x["nome"] == "Da leggere in sala").cloned().unwrap();
    assert_eq!((&there["dinamica"], &there["libri"], other.titles(&format!("/api/books?raccolta={}&sort=raccolta", there["id"]))), (&json!(true), &json!(2), vec!["Alfa".to_string(), "Beta".into()]));
}
