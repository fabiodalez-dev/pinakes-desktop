//! Places inside places, and putting things on them by reading codes.
mod common;
use common::*;
use serde_json::{json, Value};

fn place(l: &Lib, up: Option<i64>, kind: &str, name: &str) -> i64 { l.post("/api/shelves", json!({ "nome": name, "tipo": kind, "parent_id": up }))["id"].as_i64().unwrap() }
fn way(l: &Lib, id: i64) -> String { l.get(&format!("/api/shelves/{id}"))["percorso"].as_str().unwrap().into() }
fn at(l: &Lib, id: i64) -> Value { let b = l.get(&format!("/api/books/{id}")); json!([b["posizione_id"], b["posizione_progressiva"]]) }
fn paths(l: &Lib) -> Vec<String> { l.get("/api/shelves")["items"].as_array().unwrap().iter().map(|s| s["percorso"].as_str().unwrap().into()).collect() }

/// House › room › bookcase › shelf › box, with one item in the box and one on the shelf.
fn house() -> (Lib, [i64; 5], [i64; 2]) {
    let l = lib();
    let h = place(&l, None, "casa", "Mare");
    let r = place(&l, Some(h), "stanza", "Studio");
    let c = place(&l, Some(r), "scaffale", "Libreria");
    let s = place(&l, Some(c), "mensola", "2");
    let x = place(&l, Some(s), "scatola", "Fumetti");
    let b = [l.book(json!({ "titolo": "Nella scatola", "posizione_id": x })), l.book(json!({ "titolo": "Sulla mensola", "posizione_id": s }))];
    (l, [h, r, c, s, x], b)
}

#[test]
fn a_box_moves_with_everything_in_it() {
    let (l, [h, r, c, s, x], [a, b]) = house();
    assert_eq!(way(&l, x), "Mare · Studio · Libreria · 2 · Fumetti");
    // a room gives all that stands inside it, the shelf itself only what lies on it
    for i in [h, r, c, s] { assert_eq!(l.get(&format!("/api/books?posizione={i}"))["total"], 2); }
    assert_eq!(l.titles(&format!("/api/books?posizione={x}")), ["Nella scatola"]);
    assert_eq!(l.titles(&format!("/api/books?posto={s}")), ["Sulla mensola"]);
    let o = l.get("/api/overview");
    assert!(o["posizioni"].as_array().unwrap().iter().find(|p| p["id"] == h).unwrap()["n"] == 2, "{o}");
    let other = place(&l, None, "stanza", "Cantina");
    l.put(&format!("/api/shelves/{x}"), json!({ "parent_id": other }));
    assert_eq!((way(&l, x), at(&l, a)), ("Cantina · Fumetti".into(), json!([x, 1])));
    assert_eq!(l.titles(&format!("/api/books?posizione={other}")), ["Nella scatola"]);
    assert_eq!(l.titles(&format!("/api/books?posizione={h}")), ["Sulla mensola"]);
    // a new name reaches everything below
    l.put(&format!("/api/shelves/{r}"), json!({ "nome": "Salotto" }));
    assert_eq!(l.get(&format!("/api/books/{b}"))["posizione"], "Mare · Salotto · Libreria · 2");
}

#[test]
fn no_place_stands_inside_itself_nor_too_deep() {
    let (l, [h, r, _, s, _], _) = house();
    for up in [h, r, s] { assert_eq!(l.no("PUT", &format!("/api/shelves/{h}"), json!({ "parent_id": up })).0, 422); }
    assert_eq!(l.no("POST", "/api/shelves/merge", json!({ "tieni": s, "altri": [r] })).0, 422);
    let mut up = s;
    let mut refused = None;
    for i in 0..20 {
        let (code, v) = l.call("POST", "/api/shelves", json!({ "nome": format!("S{i}"), "tipo": "scatola", "parent_id": up }));
        if code >= 400 { refused = Some(code); break; }
        up = v["id"].as_i64().unwrap();
    }
    assert_eq!(refused, Some(422));
    // two with the same name side by side would be told apart by nobody
    assert_eq!(l.no("POST", "/api/shelves", json!({ "nome": "Studio", "tipo": "stanza", "parent_id": h })).0, 409);
    assert_eq!(l.no("POST", "/api/shelves", json!({ "nome": " ", "tipo": "stanza" })).0, 422);
    assert_eq!(l.no("POST", "/api/shelves", json!({ "nome": "X", "tipo": "nave" })).0, 422);
    assert_eq!(l.no("POST", "/api/shelves", json!({ "nome": "X", "tipo": "stanza", "parent_id": 999 })).0, 422);
}

#[test]
fn room_bookcase_and_shelf_are_still_enough() {
    let l = lib();
    let a = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "1" }))["id"].as_i64().unwrap();
    let b = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" }))["id"].as_i64().unwrap();
    assert_eq!(paths(&l), ["Studio", "Studio · Alta", "Studio · Alta · 1", "Studio · Alta · 2"]);
    assert_eq!(l.no("POST", "/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" })).0, 409);
    assert_eq!(l.no("POST", "/api/shelves", json!({ "stanza": "Studio", "mensola": "2" })).0, 422);
    // the old way of moving a shelf: writing another room. The one left empty goes
    let i = l.book(json!({ "titolo": "Uno", "posizione_id": a }));
    for x in [a, b] { let m = l.get(&format!("/api/shelves/{x}"))["mensola"].clone(); l.put(&format!("/api/shelves/{x}"), json!({ "stanza": "Camera", "scaffale": "Alta", "mensola": m })); }
    assert_eq!(paths(&l), ["Camera", "Camera · Alta", "Camera · Alta · 1", "Camera · Alta · 2"]);
    assert_eq!(at(&l, i), json!([a, 1]));
    // without its shelf it is the bookcase
    l.put(&format!("/api/shelves/{a}"), json!({ "stanza": "Camera", "scaffale": "Alta", "mensola": "" }));
    assert_eq!((paths(&l), at(&l, i)), (["Camera", "Camera · Alta", "Camera · Alta · 2"].map(String::from).to_vec(), json!([a, 1])));
    // and a bookcase that becomes one of its shelves leaves the other where it was
    l.put(&format!("/api/shelves/{a}"), json!({ "stanza": "Camera", "scaffale": "Alta", "mensola": "0" }));
    assert_eq!((paths(&l), at(&l, i)), (["Camera", "Camera · Alta", "Camera · Alta · 0", "Camera · Alta · 2"].map(String::from).to_vec(), json!([a, 1])));
}

#[test]
fn a_place_taken_away_or_joined_leaves_nothing_behind() {
    let (l, [_, r, c, s, x], [a, b]) = house();
    l.del(&format!("/api/shelves/{s}"));
    assert_eq!((way(&l, x), at(&l, b)[0].clone()), ("Mare · Studio · Libreria · Fumetti".into(), Value::Null));
    let twin = place(&l, Some(r), "scaffale", "Libreria vecchia");
    let inner = place(&l, Some(twin), "scatola", "Fumetti");
    let y = l.book(json!({ "titolo": "Altro", "posizione_id": inner }));
    l.post("/api/shelves/merge", json!({ "tieni": c, "altri": [twin] }));
    assert_eq!((at(&l, a)[0].clone(), at(&l, y)[0].clone()), (json!(x), json!(x)));
    assert_eq!(l.no("GET", &format!("/api/shelves/{twin}"), Value::Null).0, 404);
}

#[test]
fn the_sheets_give_and_take_the_same_three_columns() {
    let (l, ids, [a, b]) = house();
    let alone = l.book(json!({ "titolo": "Solo la stanza", "posizione_id": ids[1] }));
    let csv = l.file("/api/export?formato=completo");
    let text = String::from_utf8(csv.clone()).unwrap();
    assert!(text.contains("Mare › Studio") && text.contains("2 › Fumetti"), "{text}");
    let new = lib();
    assert_eq!(new.send("/api/import?esegui=1", &csv).1["nuovi"], 3);
    for i in [a, b, alone] {
        let t = l.get(&format!("/api/books/{i}"));
        let n = new.get("/api/books")["items"].as_array().unwrap().iter().find(|x| x["titolo"] == t["titolo"]).unwrap().clone();
        assert_eq!(n["posizione"], t["posizione"]);
    }
    assert_eq!(new.get("/api/shelves")["items"].as_array().unwrap().len(), 5);
    // twice the same file makes no second house
    new.send("/api/import?esegui=1", &csv);
    assert_eq!(new.get("/api/shelves")["items"].as_array().unwrap().len(), 5);
    // the bundle of Pinakes web too, and the file of before
    new.send("/api/import?esegui=1", "titolo;stanza;scaffale;mensola\nVecchio;Studio;Alta;3\n".as_bytes());
    assert_eq!(new.get("/api/books?q=vecchio")["items"][0]["posizione"], "Studio · Alta · 3");
}

#[test]
fn a_backup_keeps_the_tree_and_a_ring_in_it_is_undone() {
    let (l, [h, _, _, s, x], _) = house();
    let zip = l.file("/api/backup");
    let new = lib();
    let (code, v) = new.send("/api/restore", &zip);
    assert_eq!(code, 200, "{v}");
    assert_eq!(paths(&new), paths(&l));
    l.0.db().execute("UPDATE posizioni SET parent_id = ?, percorso = 'falso' WHERE id = ?", [s, h]).unwrap();
    let (code, v) = new.send("/api/restore", &l.file("/api/backup"));
    assert_eq!(code, 200, "{v}");
    let p = paths(&new);
    assert!(p.len() == 5 && !p.iter().any(|p| p == "falso"), "{p:?}");
    assert!(new.get(&format!("/api/books?posizione={x}"))["total"] == 1);
}

#[test]
fn things_go_on_the_shelf_as_they_are_read() {
    let l = lib();
    let (from, to) = (place(&l, None, "scaffale", "Vecchio"), place(&l, None, "scaffale", "Nuovo"));
    let there = l.book(json!({ "titolo": "C’era già", "posizione_id": to }));
    let a = l.book(json!({ "titolo": "A", "isbn13": "9788807900389", "posizione_id": from }));
    let b = l.book(json!({ "titolo": "B", "posizione_id": from }));
    let c = l.book(json!({ "titolo": "C" }));
    let read = |code: &str, on: Option<i64>| l.post("/api/moves", json!({ "codice": code, "posizione_id": on }));
    assert_eq!(l.no("POST", "/api/moves", json!({ "codice": "9788807900389" })).0, 409);
    let p = read(&format!("http://192.168.1.4:8123/#/c/POS-{to:06}"), None);
    assert!(p["tipo"] == "posto" && p["posto"]["id"] == to, "{p}");
    let moves: Vec<Value> = [format!("LIB-{b:06}"), "978-88-07-90038-9".into(), format!("lib-{c:06}-1")].iter().map(|k| read(k, Some(to))["mossa"].clone()).collect();
    assert_eq!([at(&l, there), at(&l, b), at(&l, a), at(&l, c)], [json!([to, 1]), json!([to, 2]), json!([to, 3]), json!([to, 4])]);
    assert!(moves[1]["da"]["percorso"] == "Vecchio" && moves[1]["a"]["percorso"] == "Nuovo" && moves[2]["da"]["percorso"].is_null(), "{moves:?}");
    assert_eq!(read("9999", Some(to))["tipo"], "ignoto");
    // one of them went elsewhere meanwhile: it stays there, the others go back where they were
    l.put(&format!("/api/books/{c}"), json!({ "posizione_id": from }));
    let r = l.post("/api/moves/undo", json!({ "mosse": moves }));
    assert_eq!(r, json!({ "rimessi": 2, "lasciati": ["C"] }));
    assert_eq!([at(&l, a), at(&l, b), at(&l, c)[0].clone()], [json!([from, 1]), json!([from, 2]), json!(from)]);
}

#[test]
fn of_several_copies_only_the_one_read_moves() {
    let l = lib();
    let (from, to) = (place(&l, None, "scaffale", "Vecchio"), place(&l, None, "scaffale", "Nuovo"));
    let b = l.book(json!({ "titolo": "Due copie", "copie_totali": 2, "posizione_id": from }));
    let place_of = |n: usize| l.get(&format!("/api/books/{b}"))["esemplari"][n]["scaffale_"]["percorso"].clone();
    let r = l.post("/api/moves", json!({ "codice": format!("LIB-{b:06}"), "posizione_id": to }));
    assert!(r["tipo"] == "scegli" && r["copie"].as_array().unwrap().len() == 2, "{r}");
    let first = l.post("/api/moves", json!({ "copia_id": r["copie"][0]["copia_id"], "posizione_id": to }))["mossa"].clone();
    assert_eq!((place_of(0), place_of(1)), (json!("Nuovo"), json!("Vecchio")));
    let second = l.post("/api/moves", json!({ "codice": format!("LIB-{b:06}-2"), "posizione_id": to }))["mossa"].clone();
    assert_eq!((second["da"]["percorso"].clone(), place_of(1)), (json!("Vecchio"), json!("Nuovo")));
    l.post("/api/moves/undo", json!({ "mosse": [first, second] }));
    assert_eq!((place_of(0), place_of(1)), (json!("Vecchio"), json!("Vecchio")));
    assert!(l.get(&format!("/api/books/{b}"))["esemplari"][1]["propria"].is_null());
}
