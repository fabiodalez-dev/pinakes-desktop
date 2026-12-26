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
