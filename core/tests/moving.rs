//! Moving house: what goes into the boxes, where it came from, the day they arrive, and how the move ends.
mod common;
use common::*;
use serde_json::{json, Value};

fn place(l: &Lib, up: Option<i64>, kind: &str, name: &str) -> i64 { l.post("/api/shelves", json!({ "nome": name, "tipo": kind, "parent_id": up }))["id"].as_i64().unwrap() }
fn at(l: &Lib, id: i64) -> Value { let b = l.get(&format!("/api/books/{id}")); json!([b["posizione_id"], b["posizione_progressiva"]]) }
fn said(l: &Lib, id: i64) -> String { l.get(&format!("/api/books/{id}"))["posizione"].as_str().unwrap_or("").into() }
fn code(b: i64) -> String { format!("LIB-{b:06}") }
fn pack(l: &Lib, s: &Value, b: i64) -> Value { l.post(&format!("/api/moving/boxes/{}/pack", s["id"]), json!({ "codice": code(b) })) }
fn open(l: &Lib) -> Value { l.get("/api/moving")["aperto"].clone() }
fn a_box(l: &Lib, id: &Value) -> Value { l.get(&format!("/api/moving/boxes/{id}")) }

/// A shelf with three books on it, and a move with its first box.
fn house() -> (Lib, i64, [i64; 3], i64, Value) {
    let l = lib();
    let room = place(&l, None, "stanza", "Studio");
    let s = place(&l, Some(room), "scaffale", "Libreria");
    let b = ["Primo", "Secondo", "Terzo"].map(|t| l.book(json!({ "titolo": t, "posizione_id": s, "numero_pagine": 300, "autori": [{ "nome": "Anna Rossi" }] })));
    let t = l.post("/api/moving", json!({ "nome": "Casa nuova" }))["id"].as_i64().unwrap();
    let first = l.post(&format!("/api/moving/{t}/boxes"), json!({}));
    (l, s, b, t, first)
}

#[test]
fn where_a_thing_came_from_is_remembered_and_it_goes_back() {
    let (l, s, [_, b, _], t, x) = house();
    assert!(x["numero"] == 1 && x["codice"].as_str().unwrap().starts_with("POS-") && x["dentro"] == 0, "{x}");
    let r = pack(&l, &x, b);
    assert!(r["tipo"] == "messo" && r["voce"]["da_percorso"] == "Studio · Libreria" && r["voce"]["da_progressiva"] == 2 && r["voce"]["autore"] == "Anna Rossi" && r["scatola"]["dentro"] == 1, "{r}");
    // the record, the list and the search all say where it is, as they say any place
    assert_eq!(said(&l, b), "Nella scatola 1 · trasloco «Casa nuova»");
    // in a box nothing has a number of its own: the sentence is all there is to say
    assert!(l.get(&format!("/api/books/{b}"))["posizione_progressiva"].is_null());
    l.put(&format!("/api/moving/boxes/{}", x["id"]), json!({ "destinazione": " studio " }));
    assert_eq!(said(&l, b), "Nella scatola 1 · trasloco «Casa nuova» · destinazione: studio");
    for q in ["/api/books?q=Secondo", "/api/books?sort=posizione"] { assert!(l.get(q)["items"].as_array().unwrap().iter().any(|i| i["id"] == b && i["posizione"] == said(&l, b)), "{q}"); }
    // a place of the new house says more than a word, and the name of the move is followed
    let new = place(&l, None, "stanza", "Mansarda");
    l.put(&format!("/api/moving/boxes/{}", x["id"]), json!({ "destinazione_id": new }));
    l.put(&format!("/api/moving/{t}"), json!({ "nome": "Via Roma" }));
    assert_eq!(said(&l, b), "Nella scatola 1 · trasloco «Via Roma» · destinazione: Mansarda");
    // the ways are written again whenever a place changes: a box goes on saying what it is
    l.put(&format!("/api/shelves/{new}"), json!({ "nome": "Soffitta" }));
    assert_eq!(said(&l, b), "Nella scatola 1 · trasloco «Via Roma» · destinazione: Soffitta");
    assert_eq!(l.no("PUT", &format!("/api/moving/boxes/{}", x["id"]), json!({ "destinazione_id": 999 })).0, 422);
    let v = a_box(&l, &x["id"])["voci"].clone();
    assert!(v.as_array().unwrap().len() == 1 && v[0]["torna"] == 1 && v[0]["titolo"] == "Secondo", "{v}");
    let r = l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }));
    assert_eq!((r["rimessi"].clone(), at(&l, b)), (json!(1), json!([s, 2])));
    // taken out while the boxes are being filled, it is as if it had never gone in
    assert!(a_box(&l, &x["id"])["voci"].as_array().unwrap().is_empty() && open(&l)["messi"] == 0);
}

#[test]
fn a_place_that_is_gone_takes_nothing_back() {
    let (l, s, [a, b, _], _, x) = house();
    let none = l.book(json!({ "titolo": "Senza posto" }));
    for i in [a, b, none] { pack(&l, &x, i); }
    l.del(&format!("/api/shelves/{s}"));
    let v = a_box(&l, &x["id"])["voci"].clone();
    assert!(v[0]["torna"] == 0 && v[0]["da_percorso"] == "Studio · Libreria" && v[2]["torna"] == 1 && v[2]["da_percorso"] == "", "{v}");
    let r = l.post("/api/moving/back", json!({ "voci": [v[0]["id"], v[2]["id"]] }));
    assert!(r["rimessi"] == 1 && r["lasciati"] == json!(["Primo"]), "{r}");
    assert_eq!((at(&l, none), a_box(&l, &x["id"])["dentro"].clone()), (json!([null, null]), json!(2)));
}

#[test]
fn what_is_out_on_loan_stays_out_of_the_boxes() {
    let (l, s, [a, b, c], t, x) = house();
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Marta", "data_prestito": "2025-01-01" }));
    let r = pack(&l, &x, b);
    assert!(r["tipo"] == "prestito" && r["persona"] == "Marta" && r["titolo"] == "Secondo", "{r}");
    assert_eq!(at(&l, b), json!([s, 2]));
    let p = l.get(&format!("/api/moving/plan?posto={s}"));
    assert!(p["titoli"] == 2 && p["in_prestito"][0]["titolo"] == "Secondo" && p["in_prestito"][0]["persona"] == "Marta", "{p}");
    let r = l.post(&format!("/api/moving/{t}/shelf"), json!({ "posto": s }));
    assert!(r["voci"].as_array().unwrap().len() == 2 && r["in_prestito"].as_array().unwrap().len() == 1, "{r}");
    assert!(said(&l, a).starts_with("Nella scatola") && said(&l, c).starts_with("Nella scatola") && said(&l, b) == "Studio · Libreria");
    let all = l.get("/api/moving");
    assert!(all["in_prestito"].as_array().unwrap().len() == 1 && all["in_prestito"][0]["libro_id"] == b, "{all}");
}

#[test]
fn of_several_copies_only_the_one_read_goes_in() {
    let (l, s, _, _, x) = house();
    let b = l.book(json!({ "titolo": "Tre copie", "copie_totali": 3, "posizione_id": s }));
    let own = |n: usize| l.get(&format!("/api/books/{b}"))["esemplari"][n]["scaffale_"]["percorso"].clone();
    let r = pack(&l, &x, b);
    assert!(r["tipo"] == "scegli" && r["copie"].as_array().unwrap().len() == 3, "{r}");
    let r = l.post(&format!("/api/moving/boxes/{}/pack", x["id"]), json!({ "copia_id": r["copie"][1]["copia_id"] }));
    assert!(r["tipo"] == "messo" && r["voce"]["numero"] == 2 && r["voce"]["copie_totali"] == 3, "{r}");
    assert_eq!((own(0), own(2), a_box(&l, &x["id"])["dentro"].clone()), (json!("Studio · Libreria"), json!("Studio · Libreria"), json!(1)));
    assert!(own(1).as_str().unwrap().starts_with("Nella scatola 1"));
    // the code of the copy itself is enough; then the first one, which leaves the last where it stood
    assert_eq!(l.post(&format!("/api/moving/boxes/{}/pack", x["id"]), json!({ "codice": format!("{}-2", code(b)) }))["tipo"], "gia");
    assert_eq!(l.post(&format!("/api/moving/boxes/{}/pack", x["id"]), json!({ "codice": format!("{}-1", code(b)) }))["tipo"], "messo");
    assert_eq!((own(2), a_box(&l, &x["id"])["dentro"].clone()), (json!("Studio · Libreria"), json!(2)));
    let v: Vec<Value> = a_box(&l, &x["id"])["voci"].as_array().unwrap().iter().map(|v| v["id"].clone()).collect();
    assert_eq!(l.post("/api/moving/back", json!({ "voci": v }))["rimessi"], 2);
    assert_eq!((own(0), own(1), own(2)), (json!("Studio · Libreria"), json!("Studio · Libreria"), json!("Studio · Libreria")));
    let k = l.get(&format!("/api/books/{b}"))["esemplari"].clone();
    assert!(k[1]["propria"].is_null() && k[2]["propria"].is_null(), "they stand with the first one again: {k}");
}

#[test]
fn the_same_code_read_twice_goes_in_once() {
    let (l, _, [a, b, _], t, x) = house();
    assert_eq!((pack(&l, &x, a)["tipo"].clone(), pack(&l, &x, a)["tipo"].clone()), (json!("messo"), json!("gia")));
    assert!(a_box(&l, &x["id"])["voci"].as_array().unwrap().len() == 1 && open(&l)["dentro"] == 1);
    // the label of another box is where the next ones go; from one box to the other it still came from the shelf
    let y = l.post(&format!("/api/moving/{t}/boxes"), json!({}));
    let r = l.post(&format!("/api/moving/boxes/{}/pack", x["id"]), json!({ "codice": y["codice"] }));
    assert!(r["tipo"] == "scatola" && r["scatola"]["numero"] == 2, "{r}");
    let r = pack(&l, &y, a);
    assert!(r["tipo"] == "messo" && r["voce"]["da_percorso"] == "Studio · Libreria" && r["voce"]["da_progressiva"] == 1, "{r}");
    assert!(a_box(&l, &x["id"])["dentro"] == 0 && a_box(&l, &y["id"])["dentro"] == 1 && open(&l)["messi"] == 1);
    assert_eq!(pack(&l, &y, 999)["tipo"], "ignoto");
    assert_eq!(l.post(&format!("/api/moving/boxes/{}/pack", y["id"]), json!({ "codice": "POS-999999" }))["tipo"], "ignoto");
    let shelf = l.get(&format!("/api/books/{b}"))["posizione_id"].clone();
    assert_eq!(l.no("POST", &format!("/api/moving/boxes/{}/pack", y["id"]), json!({ "codice": format!("POS-{:06}", shelf.as_i64().unwrap()) })).0, 422);
}

#[test]
fn a_closed_box_is_as_it_was_closed_and_empties_itself_when_unpacked() {
    let (l, s, [a, b, c], t, x) = house();
    for i in [a, b] { pack(&l, &x, i); }
    let id = x["id"].clone();
    assert!(!l.put(&format!("/api/moving/boxes/{id}"), json!({ "chiusa": true }))["chiusa"].is_null());
    assert_eq!(l.no("POST", &format!("/api/moving/boxes/{id}/pack"), json!({ "codice": code(c) })).0, 409);
    let v = a_box(&l, &id)["voci"].clone();
    assert_eq!(l.no("POST", "/api/moving/back", json!({ "voci": [v[0]["id"]] })).0, 409);
    assert_eq!(at(&l, a), json!([x["posizione_id"], null]));
    // open again, it takes more
    l.put(&format!("/api/moving/boxes/{id}"), json!({ "chiusa": false }));
    assert_eq!(pack(&l, &x, c)["tipo"], "messo");
    // the day it arrives: its label, or the number written on it
    let y = l.post(&format!("/api/moving/{t}/boxes"), json!({ "destinazione": "cantina" }));
    let r = l.post(&format!("/api/moving/{t}/arrive"), json!({ "codice": format!("http://192.168.1.2:8000/#/c/{}", x["codice"].as_str().unwrap()) }));
    assert!(r["tipo"] == "arrivata" && !r["scatola"]["arrivata"].is_null() && !r["scatola"]["chiusa"].is_null(), "{r}");
    assert_eq!(l.post(&format!("/api/moving/{t}/arrive"), json!({ "codice": "1" }))["tipo"], "gia");
    assert_eq!(l.post(&format!("/api/moving/{t}/arrive"), json!({ "codice": "7" }))["tipo"], "ignoto");
    let m = open(&l);
    assert!(m["arrivata"] == 1 && m["scatole"].as_array().unwrap().len() == 2 && m["scatole"][1]["arrivata"].is_null() && m["scatole"][1]["dove"] == "cantina", "{m}");
    // one goes back where it was, the others on a shelf of the new house by reading their codes: the box knows by itself
    let v = a_box(&l, &id)["voci"].clone();
    assert_eq!(l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }))["rimessi"], 1);
    let x1 = a_box(&l, &id);
    assert!(at(&l, a) == json!([s, 1]) && x1["dentro"] == 2 && x1["messi"] == 3 && x1["svuotata"].is_null() && !x1["voci"][0]["tolta"].is_null(), "{x1}");
    assert_eq!(l.no("PUT", &format!("/api/moving/boxes/{id}"), json!({ "arrivata": false })).0, 409);
    let new = place(&l, None, "scaffale", "Nuova libreria");
    let first = l.post("/api/moves", json!({ "codice": code(b), "posizione_id": new }));
    assert_eq!(a_box(&l, &id)["dentro"], 1);
    l.post("/api/moves", json!({ "codice": code(c), "posizione_id": new }));
    let x2 = a_box(&l, &id);
    assert!(x2["dentro"] == 0 && !x2["svuotata"].is_null() && open(&l)["svuotata"] == 1, "{x2}");
    // taken back, it is in the box again, with the shelf it came from
    l.post("/api/moves/undo", json!({ "mosse": [first["mossa"]] }));
    let x3 = a_box(&l, &id);
    assert!(x3["dentro"] == 1 && x3["svuotata"].is_null() && x3["voci"].as_array().unwrap().iter().any(|v| v["tolta"].is_null() && v["da_percorso"] == "Studio · Libreria" && v["da_progressiva"] == 2), "{x3}");
    assert_eq!(l.no("DELETE", &format!("/api/moving/boxes/{id}"), Value::Null).0, 409);
    l.del(&format!("/api/moving/boxes/{}", y["id"]));
    assert_eq!(open(&l)["scatole"].as_array().unwrap().len(), 1);
}

#[test]
fn what_is_put_in_a_box_from_the_page_of_the_shelves_is_remembered_too() {
    let (l, s, [a, b, _], _, x) = house();
    let m = l.post("/api/moves", json!({ "codice": code(b), "posizione_id": x["posizione_id"] }))["mossa"].clone();
    let v = a_box(&l, &x["id"])["voci"].clone();
    assert!(v.as_array().unwrap().len() == 1 && v[0]["da_percorso"] == "Studio · Libreria" && v[0]["da_progressiva"] == 2, "{v}");
    assert!(m["a"]["progressiva"].is_null() && l.get(&format!("/api/books/{b}"))["posizione_progressiva"].is_null(), "{m}");
    l.post("/api/moves/undo", json!({ "mosse": [m] }));
    assert!(a_box(&l, &x["id"])["voci"].as_array().unwrap().is_empty() && at(&l, b) == json!([s, 2]));
    // and by writing the place in the record: where it came from nobody said
    l.put(&format!("/api/books/{a}"), json!({ "posizione_id": x["posizione_id"] }));
    let v = a_box(&l, &x["id"])["voci"].clone();
    assert!(v.as_array().unwrap().len() == 1 && v[0]["libro_id"] == a && v[0]["da_percorso"].is_null() && v[0]["torna"] == 0, "{v}");
    assert_eq!(l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }))["lasciati"], json!(["Primo"]));
}

#[test]
fn a_move_ends_and_stays_as_history() {
    let (l, s, [a, b, c], t, x) = house();
    let y = l.post(&format!("/api/moving/{t}/boxes"), json!({}));
    let z = l.post(&format!("/api/moving/{t}/boxes"), json!({}));
    pack(&l, &x, a); pack(&l, &y, b);
    assert_eq!(l.no("POST", "/api/moving", json!({ "nome": "Un altro" })).0, 409);
    assert_eq!(l.no("DELETE", &format!("/api/moving/{t}"), Value::Null).0, 409);
    for i in [&x, &y] { l.put(&format!("/api/moving/boxes/{}", i["id"]), json!({ "arrivata": true })); }
    let v = a_box(&l, &x["id"])["voci"].clone();
    l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }));
    let before = l.get("/api/books")["total"].clone();
    let m = l.post(&format!("/api/moving/{t}/close"), json!({}));
    assert!(!m["finito"].is_null() && m["messi"] == 2 && m["dentro"] == 1 && m["svuotata"] == 1 && m["rimasti"][0]["titolo"] == "Secondo" && m["rimasti"][0]["scatola"] == 2, "{m}");
    // nothing left the library; the boxes that are empty are no longer places, the one that is not still is
    assert_eq!((l.get("/api/books")["total"].clone(), at(&l, a), at(&l, c)), (before, json!([s, 1]), json!([s, 3])));
    for i in [&x, &z] { assert_eq!(l.no("GET", &format!("/api/shelves/{}", i["posizione_id"]), Value::Null).0, 404); }
    assert_eq!(at(&l, b), json!([y["posizione_id"], null]));
    assert!(l.get("/api/copies")["items"].as_array().unwrap().iter().any(|k| k["motivo"] == "trasloco"));
    for (m_, p) in [("POST", format!("/api/moving/boxes/{}/pack", y["id"])), ("POST", format!("/api/moving/{t}/boxes")), ("PUT", format!("/api/moving/boxes/{}", y["id"])), ("POST", format!("/api/moving/{t}/close"))] { assert_eq!(l.no(m_, &p, json!({ "codice": code(c) })).0, 409, "{p}"); }
    let all = l.get("/api/moving");
    assert!(all["aperto"].is_null() && all["passati"][0]["nome"] == "Casa nuova" && all["passati"][0]["scatole"] == 3 && all["passati"][0]["messi"] == 2, "{all}");
    // found again later: the last box goes, and the place of the move after it
    let room = m["posizione_id"].clone();
    l.put(&format!("/api/books/{b}"), json!({ "posizione_id": s }));
    let m = l.get(&format!("/api/moving/{t}"));
    assert!(m["dentro"] == 0 && m["rimasti"].as_array().unwrap().is_empty() && m["posizione_id"].is_null(), "{m}");
    for p in [&y["posizione_id"], &room] { assert_eq!(l.no("GET", &format!("/api/shelves/{p}"), Value::Null).0, 404); }
    // another one begins, with boxes as wide as the last; one begun by mistake goes away
    l.put(&format!("/api/moving/{t}"), json!({ "nota": "Finito in due giorni" }));
    assert_eq!(l.no("POST", "/api/moving", json!({ "nome": " " })).0, 422);
    assert_eq!(l.no("POST", "/api/moving", json!({ "nome": "Stretto", "larghezza_scatola": 2 })).0, 422);
    let n = l.post("/api/moving", json!({ "nome": "Casa nuova", "larghezza_scatola": "50" }));
    assert!(n["larghezza_scatola"] == 50 && n["id"] != t, "{n}");
    let w = l.post(&format!("/api/moving/{}/boxes", n["id"]), json!({}));
    l.del(&format!("/api/moving/{}", n["id"]));
    assert_eq!(l.no("GET", &format!("/api/shelves/{}", w["posizione_id"]), Value::Null).0, 404);
    assert_eq!(l.post("/api/moving", json!({ "nome": "Terza" }))["larghezza_scatola"], 35);
}

#[test]
fn what_goes_in_the_bin_or_away_is_no_longer_counted() {
    let (l, _, [a, b, c], _, x) = house();
    for i in [a, b, c] { pack(&l, &x, i); }
    l.del(&format!("/api/books/{a}"));
    let v = a_box(&l, &x["id"]);
    assert!(v["dentro"] == 2 && v["voci"].as_array().unwrap().len() == 2 && open(&l)["dentro"] == 2, "{v}");
    l.post(&format!("/api/books/{a}/restore"), json!({}));
    assert_eq!(a_box(&l, &x["id"])["dentro"], 3);
    l.del(&format!("/api/books/{b}")); l.del(&format!("/api/trash/{b}"));
    let v = a_box(&l, &x["id"]);
    assert!(v["dentro"] == 2 && v["messi"] == 2, "{v}");
    // a box that arrived with only what is in the bin left in it is an empty one
    l.put(&format!("/api/moving/boxes/{}", x["id"]), json!({ "arrivata": true }));
    let v = a_box(&l, &x["id"])["voci"].clone();
    l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }));
    l.del(&format!("/api/books/{c}"));
    assert!(!a_box(&l, &x["id"])["svuotata"].is_null());
}

#[test]
fn a_shelf_fills_as_many_boxes_as_it_takes() {
    let (l, s, b, t, x) = house();
    let more = ["Quarto", "Quinto"].map(|n| l.book(json!({ "titolo": n, "posizione_id": s, "numero_pagine": 300 })));
    // 300 pages are a little less than two centimetres: two in a box of five
    l.put(&format!("/api/moving/{t}"), json!({ "larghezza_scatola": 5 }));
    let p = l.get(&format!("/api/moving/plan?posto={s}"));
    assert!(p["titoli"] == 5 && p["scatole"] == 3 && p["centimetri"] == 10 && p["larghezza_scatola"] == 5 && p["posto"]["percorso"] == "Studio · Libreria", "{p}");
    // the room it stands in gives the same, and a box of the move is not packed again
    let room = l.get(&format!("/api/shelves/{s}"))["parent_id"].as_i64().unwrap();
    assert_eq!(l.get(&format!("/api/moving/plan?posto={room}"))["scatole"], 3);
    let r = l.post(&format!("/api/moving/{t}/shelf"), json!({ "posto": room, "destinazione": "sala" }));
    assert!(r["scatole"].as_array().unwrap().len() == 3 && r["voci"].as_array().unwrap().len() == 5, "{r}");
    let m = open(&l);
    let n: Vec<_> = m["scatole"].as_array().unwrap().iter().map(|s| (s["numero"].as_i64().unwrap(), s["dentro"].as_i64().unwrap(), s["dove"].as_str().unwrap_or("").to_string())).collect();
    assert_eq!(n, [(1, 0, "".into()), (2, 2, "sala".into()), (3, 2, "sala".into()), (4, 1, "sala".into())]);
    // in the order of the shelf
    assert_eq!(a_box(&l, &m["scatole"][1]["id"])["voci"].as_array().unwrap().iter().map(|v| v["libro_id"].as_i64().unwrap()).collect::<Vec<_>>(), [b[0], b[1]]);
    assert_eq!(a_box(&l, &m["scatole"][3]["id"])["voci"][0]["libro_id"], more[1]);
    assert_eq!(l.no("POST", &format!("/api/moving/{t}/shelf"), json!({ "posto": s })).0, 422);
    // taken back with one click: everything where it was, and the boxes made for it gone
    let r = l.post("/api/moving/back", json!({ "voci": r["voci"], "scatole": r["scatole"] }));
    assert!(r["rimessi"] == 5 && r["lasciati"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!((at(&l, b[2]), at(&l, more[1]), open(&l)["scatole"].as_array().unwrap().len()), (json!([s, 3]), json!([s, 5]), 1));
    assert_eq!(open(&l)["scatole"][0]["id"], x["id"]);
}

#[test]
fn the_paper_of_a_move() {
    let (l, _, [a, b, _], t, x) = house();
    l.put(&format!("/api/books/{a}"), json!({ "prezzo": 12.5 }));
    pack(&l, &x, a); pack(&l, &x, b);
    for q in ["contenuto", &format!("contenuto&scatola={}", x["id"]), "riepilogo", "valori"] { assert!(l.file(&format!("/api/moving/{t}/paper?cosa={q}")).starts_with(b"%PDF"), "{q}"); }
    assert_eq!(l.no("GET", &format!("/api/moving/{t}/paper?cosa=altro"), Value::Null).0, 422);
    assert_eq!(l.no("GET", &format!("/api/moving/{t}/paper?cosa=contenuto&scatola=999"), Value::Null).0, 422);
    let label = l.file(&format!("/api/labels?cosa=scatole&trasloco={t}&misura=altra&larghezza=148&altezza=105"));
    assert!(label.starts_with(b"%PDF"));
    // the number is read from the other side of a room: nothing on the label is taller, and it takes a good part of it
    let w = pinakes_core::pdf::words(&pinakes_core::pdf::Bytes(std::sync::Arc::new(label)), 0).unwrap();
    let (tall, ch) = w.text.chars().zip(&w.at).map(|(ch, at)| (at[3] - at[1], ch)).fold((0.0, ' '), |a, b| if b.0 > a.0 { b } else { a });
    assert!(ch == '1' && tall > 0.2, "{ch} {tall} {}", w.text);
    assert!(l.file(&format!("/api/labels?cosa=scatole&trasloco={t}&ids={}&misura=70x36", x["id"])).starts_with(b"%PDF"));
    assert_eq!(l.no("GET", "/api/labels?cosa=scatole&trasloco=999", Value::Null).0, 404);
}

#[test]
fn a_box_says_where_it_goes_in_the_language_of_the_library() {
    let (l, _, [b, _, _], _, x) = house();
    l.put(&format!("/api/moving/boxes/{}", x["id"]), json!({ "destinazione": "studio" }));
    pack(&l, &x, b);
    assert_eq!(said(&l, b), "Nella scatola 1 · trasloco «Casa nuova» · destinazione: studio");
    l.put("/api/settings", json!({ "lingua": "en" }));
    assert_eq!(said(&l, b), "In box 1 · house move “Casa nuova” · destination: studio");
}

#[test]
fn a_box_and_what_is_in_it_follow_what_happens_to_the_places() {
    let (l, s, [a, b, _], _, x) = house();
    let room = place(&l, None, "stanza", "Soggiorno");
    let [wall, window] = ["Parete", "Finestra"].map(|n| place(&l, Some(room), "scaffale", n));
    l.put(&format!("/api/moving/boxes/{}", x["id"]), json!({ "destinazione_id": wall }));
    for i in [a, b] { pack(&l, &x, i); }
    assert_eq!(said(&l, a), "Nella scatola 1 · trasloco «Casa nuova» · destinazione: Soggiorno · Parete");
    // two places of the new house become one: the box goes to the one that is left
    l.post("/api/shelves/merge", json!({ "tieni": window, "altri": [wall] }));
    assert_eq!((said(&l, a), a_box(&l, &x["id"])["destinazione_id"].clone()), ("Nella scatola 1 · trasloco «Casa nuova» · destinazione: Soggiorno · Finestra".into(), json!(window)));
    // and the same of the old house: what came from the one goes back to the other
    let other = place(&l, l.get(&format!("/api/shelves/{s}"))["parent_id"].as_i64(), "scaffale", "Vetrina");
    l.post("/api/shelves/merge", json!({ "tieni": other, "altri": [s] }));
    let v = a_box(&l, &x["id"])["voci"].clone();
    assert!(v[0]["torna"] == 1 && v[0]["da_percorso"] == "Studio · Vetrina", "{v}");
    assert_eq!((l.post("/api/moving/back", json!({ "voci": [v[0]["id"]] }))["rimessi"].clone(), at(&l, a)[0].clone()), (json!(1), json!(other)));
    // the place a box was going to is taken away: it goes nowhere, and says so at once
    l.del(&format!("/api/shelves/{window}"));
    assert_eq!((said(&l, b), a_box(&l, &x["id"])["dove"].clone()), ("Nella scatola 1 · trasloco «Casa nuova»".into(), Value::Null));
}

/// A whole library in its boxes: ten thousand items, more than eight hundred boxes. The limits are wide, as in `thousands.rs`:
/// they catch what looks at the whole library once for each box, not a busy computer.
#[test]
fn a_whole_library_in_boxes_keeps_nobody_waiting() {
    let l = lib();
    let room = place(&l, None, "stanza", "Biblioteca");
    let shelves: Vec<i64> = (0..25).map(|i| place(&l, Some(room), "scaffale", &format!("Scaffale {i}"))).collect();
    {
        let c = l.0.db();
        c.execute_batch("BEGIN").unwrap();
        for i in 0..10_000 {
            c.execute("INSERT INTO libri (titolo, posizione_id, posizione_progressiva, numero_pagine) VALUES (?, ?, ?, 400)", rusqlite::params![format!("Libro {i}"), shelves[i % 25], (i / 25 + 1) as i64]).unwrap();
            c.execute("INSERT INTO copie (libro_id, numero) VALUES (last_insert_rowid(), 1)", []).unwrap();
        }
        c.execute_batch("COMMIT").unwrap();
    }
    let mut slow = vec![];
    let mut time = |what: &str, most: u128, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        let ms = t.elapsed().as_millis();
        println!("{what:36} {ms:6} ms (at most {most})");
        if ms > most { slow.push(format!("{what}: {ms} ms, at most {most}")); }
    };
    let t = l.post("/api/moving", json!({ "nome": "Tutto" }))["id"].as_i64().unwrap();
    time("the plan of everything", 3_000, &mut || { assert_eq!(l.get(&format!("/api/moving/plan?posto={room}"))["titoli"], 10_000); });
    time("everything into boxes", 60_000, &mut || { assert_eq!(l.post(&format!("/api/moving/{t}/shelf"), json!({ "posto": room, "destinazione": "Casa nuova" }))["voci"].as_array().unwrap().len(), 10_000); });
    let m = open(&l);
    let boxes = m["scatole"].as_array().unwrap();
    assert!(boxes.len() > 700 && m["dentro"] == 10_000, "{} {}", boxes.len(), m["dentro"]);
    let (first, last) = (&boxes[0], &boxes[boxes.len() - 1]);
    let one = a_box(&l, &first["id"])["voci"][0].clone();
    time("the move", 3_000, &mut || { open(&l); });
    time("a box", 3_000, &mut || { a_box(&l, &first["id"]); });
    time("a box arrives", 1_500, &mut || { l.post(&format!("/api/moving/{t}/arrive"), json!({ "codice": first["codice"] })); });
    time("where a box goes", 1_500, &mut || { l.put(&format!("/api/moving/boxes/{}", last["id"]), json!({ "destinazione": "Cantina" })); });
    time("one thing back where it was", 1_500, &mut || { assert_eq!(l.post("/api/moving/back", json!({ "scatola": first["id"], "voci": [one["id"]] }))["rimessi"], 1); });
    time("one thing into a box", 1_500, &mut || { assert_eq!(l.post(&format!("/api/moving/boxes/{}/pack", last["id"]), json!({ "codice": code(one["libro_id"].as_i64().unwrap()) }))["tipo"], "messo"); });
    time("one thing onto a shelf", 1_500, &mut || { assert_eq!(l.post("/api/moves", json!({ "codice": code(one["libro_id"].as_i64().unwrap()), "posizione_id": shelves[0] }))["tipo"], "spostato"); });
    time("a place with another name", 1_500, &mut || { l.put(&format!("/api/shelves/{}", shelves[1]), json!({ "nome": "Scaffale rosso", "tipo": "scaffale", "parent_id": room })); });
    time("the labels of every box", 30_000, &mut || { assert!(l.file(&format!("/api/labels?cosa=scatole&trasloco={t}&misura=altra&larghezza=148&altezza=105")).starts_with(b"%PDF")); });
    time("what it all is worth", 30_000, &mut || { assert!(l.file(&format!("/api/moving/{t}/paper?cosa=valori")).starts_with(b"%PDF")); });
    time("the move ends", 10_000, &mut || { l.post(&format!("/api/moving/{t}/close"), json!({})); });
    time("the move that is over", 3_000, &mut || { assert_eq!(l.get(&format!("/api/moving/{t}"))["rimasti"].as_array().unwrap().len(), 9_999); });
    assert!(slow.is_empty(), "{slow:#?}");
}
