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

// ---- room on a shelf, and where a thing fits ------------------------------------

use pinakes_core::places::{spine, thick, How};

#[test]
fn the_spine_is_the_smallest_of_three_measures() {
    for (s, cm) in [("21 x 14 x 2,5 cm", 2.5), ("210×140×25 mm", 2.5), ("21 x 14 x 2", 2.0), ("210 x 140 x 25", 2.5), ("24 cm x 17 cm x 30 mm", 3.0), ("2 x 14 x 21 cm; 300 g", 2.0),
        ("h 21 cm, l 14 cm, sp. 2 cm", 2.0), ("21 cm × 14 cm × 18 mm", 1.8), ("8.5 x 5.5 x 1 inches", 2.54), ("20 x 13 x 2 in brossura", 2.0), ("12.5 * 19 * 1.2 CM", 1.2)] {
        let got = spine(s).unwrap_or_else(|| panic!("{s}"));
        assert!((got - cm).abs() < 0.001, "{s}: {got}");
    }
    // one measure, or two, say how tall a thing is, not how thick; and no book is half a metre thick
    for s in ["", "21 cm", "21 x 14 cm", "in-8°", "30 cm (12\")", "19 cm; 300 g", "21 x 14 x 0", "100 x 80 x 45 cm", "tre"] { assert_eq!(spine(s), None, "{s}"); }
}

#[test]
fn how_thick_a_thing_is_comes_from_its_measures_then_its_pages_then_its_kind() {
    let of = |b: Value| { let t = thick(&b); ((t.cm * 100.0).round() / 100.0, t.how) };
    // the measures written on the record win over everything else
    assert_eq!(of(json!({ "dimensioni": "21 x 14 x 3 cm", "numero_pagine": 100, "tipo_media": "libro" })), (3.0, How::Measures));
    // pages: 0,006 cm each and 0,1 of covers; the boards of a hardback add half a centimetre, pocket paper is thinner
    assert_eq!(of(json!({ "numero_pagine": 300, "tipo_media": "libro" })), (1.9, How::Pages));
    assert_eq!(of(json!({ "numero_pagine": 300, "formato": "Brossura", "dimensioni": "21 cm" })), (1.9, How::Pages));
    assert_eq!(of(json!({ "numero_pagine": 300, "formato": "Rilegato" })), (2.4, How::Pages));
    assert_eq!(of(json!({ "numero_pagine": "300", "formato": "Hardcover" })), (2.4, How::Pages));
    assert_eq!(of(json!({ "numero_pagine": 200, "formato": "Tascabile" })), (1.1, How::Pages));
    assert_eq!(of(json!({ "numero_pagine": 120, "tipo_media": "fumetto" })), (0.82, How::Pages));
    // nothing known: what things of that kind take
    for (kind, format, cm) in [("libro", "", 2.5), ("altro", "", 2.5), ("disco", "LP", 0.4), ("disco", "Vinyl, LP, Album", 0.4), ("disco", "45 giri", 0.2), ("disco", "CD", 1.0), ("disco", "", 1.0), ("disco", "Musicassetta", 1.7),
        ("dvd", "DVD", 1.4), ("dvd", "Blu-ray", 1.4), ("dvd", "", 1.4), ("dvd", "VHS", 2.5), ("videogioco", "", 1.4), ("gioco", "", 7.0), ("fumetto", "", 0.5), ("audiolibro", "", 1.0), ("libro", "CD", 1.0)] {
        assert_eq!(of(json!({ "tipo_media": kind, "formato": format })), (cm, How::Kind), "{kind} {format}");
    }
    // the booklet of a record has pages, the record is no thicker for it; and a file takes no room at all
    assert_eq!(of(json!({ "tipo_media": "disco", "formato": "CD", "numero_pagine": 24 })), (1.0, How::Kind));
    assert_eq!(of(json!({ "tipo_media": "libro", "formato": "eBook", "numero_pagine": 500 })), (0.0, How::Kind));
    // "Colpo di scena" is not an LP, "Mc Graw" no cassette
    assert_eq!(of(json!({ "tipo_media": "libro", "formato": "Colpo" })).0, 2.5);
}

/// A shelf 20 cm wide with a novel of 300 pages (1,9 cm) and two copies of a measured one (3 cm each), and what else the tests need.
fn narrow() -> (Lib, i64, [i64; 2]) {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "nome": "Stretta", "tipo": "mensola", "larghezza_cm": 20 }))["id"].as_i64().unwrap();
    let a = l.book(json!({ "titolo": "Pagine", "numero_pagine": 300, "posizione_id": s }));
    let b = l.book(json!({ "titolo": "Misure", "dimensioni": "24 x 17 x 3 cm", "copie_totali": 2, "posizione_id": s }));
    (l, s, [a, b])
}

#[test]
fn a_shelf_says_about_how_full_it_is_and_on_what_the_count_stands() {
    let (l, s, [_, b]) = narrow();
    let r = l.get(&format!("/api/shelves/{s}/room"));
    assert_eq!(r, json!({ "larghezza_cm": 20.0, "occupati_cm": 7.9, "liberi_cm": 12.1, "copie": 3, "misurate": 2, "dalle_pagine": 1, "dal_tipo": 0, "periodici": 0 }));
    // each copy counts where it stands itself; a lost one stands nowhere
    let other = place(&l, None, "mensola", "Altra");
    let k = l.get(&format!("/api/books/{b}"))["esemplari"][1]["id"].as_i64().unwrap();
    l.put(&format!("/api/exemplars/{k}"), json!({ "posizione_id": other }));
    assert_eq!(l.get(&format!("/api/shelves/{s}/room"))["occupati_cm"], 4.9);
    let o = l.get(&format!("/api/shelves/{other}/room"));
    assert!(o["occupati_cm"] == 3.0 && o["larghezza_cm"].is_null() && o["liberi_cm"].is_null(), "{o}");
    l.put(&format!("/api/exemplars/{k}"), json!({ "stato": "persa" }));
    assert_eq!(l.get(&format!("/api/shelves/{other}/room"))["copie"], 0);
    // too much on it: the room left goes below nothing, and the page says so
    l.put(&format!("/api/shelves/{s}/width"), json!({ "larghezza_cm": "4,5" }));
    let r = l.get(&format!("/api/shelves/{s}/room"));
    assert!(r["larghezza_cm"] == 4.5 && r["liberi_cm"] == -0.4, "{r}");
    assert_eq!(l.no("GET", "/api/shelves/999/room", Value::Null).0, 404);
}

#[test]
fn the_width_of_a_place_is_a_measure_or_nothing() {
    let (l, s, _) = narrow();
    assert_eq!(l.get(&format!("/api/shelves/{s}"))["larghezza_cm"], 20.0);
    for bad in [json!(0), json!(-3), json!("largo"), json!(20000), json!(true)] {
        let (st, v) = l.call("PUT", &format!("/api/shelves/{s}/width"), json!({ "larghezza_cm": bad }));
        assert!(st == 422 && v["data"]["field"] == "larghezza_cm", "{bad}: {st} {v}");
    }
    assert_eq!(l.call("PUT", &format!("/api/shelves/{s}"), json!({ "larghezza_cm": "zero" })).0, 422);
    // the dialog of a place sends it with the rest; without it nothing changes
    l.put(&format!("/api/shelves/{s}"), json!({ "nome": "Stretta", "larghezza_cm": "62,5" }));
    l.put(&format!("/api/shelves/{s}"), json!({ "nome": "Larga" }));
    assert_eq!(l.get(&format!("/api/shelves/{s}"))["larghezza_cm"], 62.5);
    // a room holds bookcases, not spines; and a shelf that becomes a room forgets its width
    let room = place(&l, None, "stanza", "Studio");
    assert_eq!(l.call("PUT", &format!("/api/shelves/{room}/width"), json!({ "larghezza_cm": 300 })).0, 422);
    l.put(&format!("/api/shelves/{s}"), json!({ "tipo": "stanza" }));
    assert!(l.get(&format!("/api/shelves/{s}")).get("larghezza_cm").is_none());
    // a place nobody measured says nothing of widths, in the list or alone: the answers are the ones they were
    l.put(&format!("/api/shelves/{s}"), json!({ "tipo": "mensola", "larghezza_cm": 30 }));
    l.put(&format!("/api/shelves/{s}/width"), json!({ "larghezza_cm": "" }));
    let all = l.get("/api/shelves");
    assert!(all["items"].as_array().unwrap().iter().all(|p| ["larghezza_cm", "riscontro_il", "riscontro_esito"].iter().all(|k| p.get(*k).is_none())), "{all}");
}

#[test]
fn where_a_thing_fits_its_genre_comes_first_then_its_series_and_its_author() {
    let l = lib();
    let shelf = |name: &str, cm: f64| l.post("/api/shelves", json!({ "nome": name, "tipo": "mensola", "larghezza_cm": cm }))["id"].as_i64().unwrap();
    // no place has a width: nothing to say
    let free = place(&l, None, "mensola", "Senza misura");
    let g = l.post("/api/genres", json!({ "nome": "Gialli" }))["id"].as_i64().unwrap();
    let book = l.book(json!({ "titolo": "Il nuovo", "numero_pagine": 300, "genere_id": g, "autori": ["Agatha Christie"], "collana": "Poirot", "posizione_id": free }));
    let f = l.get(&format!("/api/shelves/fit?libro={book}"));
    assert_eq!(f, json!({ "cm": 1.9, "come": "pagine", "larghezze": 0, "items": [] }));
    let (other, author, series, genre, full) = (shelf("A altri", 50.0), shelf("B autrice", 50.0), shelf("C collana", 50.0), shelf("D gialli", 50.0), shelf("E piena", 3.0));
    l.put(&format!("/api/shelves/{genre}"), json!({ "genere_id": g }));
    l.book(json!({ "titolo": "Stessa autrice", "autori": ["Agatha Christie"], "dimensioni": "20 x 13 x 10 cm", "posizione_id": author }));
    l.book(json!({ "titolo": "Stessa collana", "collana": "Poirot", "numero_pagine": 100, "posizione_id": series }));
    l.book(json!({ "titolo": "Ingombro", "dimensioni": "20 x 13 x 2 cm", "posizione_id": full }));
    let f = l.get(&format!("/api/shelves/fit?libro={book}"));
    let got: Vec<(i64, &str, f64)> = f["items"].as_array().unwrap().iter().map(|x| (x["id"].as_i64().unwrap(), x["perche"].as_str().unwrap(), x["liberi_cm"].as_f64().unwrap())).collect();
    // the full one has a centimetre left: not enough
    assert_eq!(got, [(genre, "genere", 50.0), (series, "collana", 49.3), (author, "autore", 40.0), (other, "", 50.0)], "{f}");
    assert!(f["larghezze"] == 5 && f["items"][0]["percorso"] == "D gialli" && f["items"][2]["occupati_cm"] == 10.0, "{f}");
    // where it stands already it is not offered again
    l.put(&format!("/api/books/{book}"), json!({ "posizione_id": other }));
    assert!(!l.get(&format!("/api/shelves/fit?libro={book}"))["items"].as_array().unwrap().iter().any(|x| x["id"] == other));
    // by centimetres alone; and for a thing not in the library yet, from what is known of it
    let by = |q: &str| l.get(&format!("/api/shelves/fit?{q}"))["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(by("cm=45"), [other, series, genre]);
    assert_eq!(by("cm=0,5"), [other, author, series, genre, full]);
    assert_eq!(by(&format!("numero_pagine=300&formato=Rilegato&genere={g}")), [genre, other, author, series]);
    let f = l.get("/api/shelves/fit?tipo_media=gioco");
    assert!(f["cm"] == 7.0 && f["come"] == "tipo", "{f}");
    for q in ["cm=tanto", "cm=-1", "libro=x", "genere=x"] { assert_eq!(l.no("GET", &format!("/api/shelves/fit?{q}"), Value::Null).0, 422, "{q}"); }
    assert_eq!(l.no("GET", "/api/shelves/fit?libro=999", Value::Null).0, 404);
}

// ---- checking a shelf ----------------------------------------------------------

/// A shelf with three things that belong on it (one with two copies, one of them elsewhere), and one that belongs elsewhere.
fn checked() -> (Lib, [i64; 2], [i64; 4]) {
    let l = lib();
    let (s, o) = (place(&l, None, "mensola", "Gialli"), place(&l, None, "mensola", "Saggi"));
    let a = l.book(json!({ "titolo": "Qui con ISBN", "isbn13": "9788807900389", "posizione_id": s }));
    let b = l.book(json!({ "titolo": "Qui senza codice", "posizione_id": s }));
    let two = l.book(json!({ "titolo": "Due copie", "isbn13": "9788845292613", "copie_totali": 2, "posizione_id": s }));
    let k = l.get(&format!("/api/books/{two}"))["esemplari"][1]["id"].as_i64().unwrap();
    l.put(&format!("/api/exemplars/{k}"), json!({ "posizione_id": o, "etichetta": "ROSSO 7" }));
    let away = l.book(json!({ "titolo": "Di un’altra mensola", "isbn13": "9788806219352", "posizione_id": o }));
    (l, [s, o], [a, b, two, away])
}
fn titles(v: &Value) -> Vec<&str> { v.as_array().unwrap().iter().map(|x| x["titolo"].as_str().unwrap()).collect() }

#[test]
fn reading_a_shelf_tells_what_is_right_missing_misplaced_unknown_and_read_twice() {
    let (l, [s, _], [a, b, two, away]) = checked();
    let check = |codes: Value| l.post(&format!("/api/shelves/{s}/check"), json!({ "codici": codes }));
    // nothing read yet: all that belongs here is still to find
    let r = check(json!([]));
    assert_eq!((titles(&r["giusti"]), titles(&r["mancanti"])), (vec![], vec!["Qui con ISBN", "Qui senza codice", "Due copie"]), "in the order they stand on the shelf");
    assert!(r["posto"]["percorso"] == "Gialli" && r["conti"] == json!({ "giusti": 0, "mancanti": 3, "in_prestito": 0, "fuori_posto": 0, "sconosciuti": 0, "doppi": 0 }), "{r}");
    // an ISBN as it is printed, the code of a label, one with the web address around it, a barcode of something else, a word
    let r = check(json!(["978-88-07-90038-9", format!("lib-{b:06}"), "9788806219352", "9788804668237", "8001234567897", "boh", "9788804668237"]));
    assert_eq!((titles(&r["giusti"]), titles(&r["mancanti"]), titles(&r["fuori_posto"])), (vec!["Qui con ISBN", "Qui senza codice"], vec!["Due copie"], vec!["Di un’altra mensola"]));
    assert!(r["fuori_posto"][0]["percorso"] == "Saggi" && r["fuori_posto"][0]["libro_id"] == away && r["giusti"][0]["libro_id"] == a, "{r}");
    let unknown = &r["sconosciuti"];
    assert_eq!(*unknown, json!([{ "codice": "9788804668237", "isbn": true, "da_aggiungere": "9788804668237", "volte": 2 }, { "codice": "8001234567897", "isbn": false, "da_aggiungere": "8001234567897", "volte": 1 }, { "codice": "boh", "isbn": false, "da_aggiungere": null, "volte": 1 }]));
    assert_eq!(r["conti"], json!({ "giusti": 2, "mancanti": 1, "in_prestito": 0, "fuori_posto": 1, "sconosciuti": 3, "doppi": 0 }));
    // where to look for the one that is missing: its other copy stands elsewhere
    assert_eq!(r["mancanti"][0]["altre"], json!([{ "codice": "ROSSO 7", "percorso": "Saggi", "stato": "", "letta": false }]));
    // the ISBN of the item with two copies: first the copy that belongs here, then the other one, then one too many
    let r = check(json!(["9788845292613"]));
    assert!(titles(&r["giusti"]) == ["Due copie"] && r["fuori_posto"].as_array().unwrap().is_empty(), "{r}");
    let r = check(json!(["9788845292613", "9788845292613"]));
    assert!(titles(&r["giusti"]) == ["Due copie"] && titles(&r["fuori_posto"]) == ["Due copie"] && r["fuori_posto"][0]["codice"] == "ROSSO 7" && r["doppi"].as_array().unwrap().is_empty(), "{r}");
    let r = check(json!(["9788845292613", "9788845292613", "9788845292613", "rosso 7"]));
    assert_eq!(r["doppi"], json!([{ "codice": "9788845292613", "volte": 4, "libro_id": two, "titolo": "Due copie", "copie_totali": 2 }]), "four readings for two copies");
    // one copy read twice
    let r = check(json!(["9788807900389", "978 88 07 90038 9", format!("LIB-{a:06}-1")]));
    assert!(titles(&r["giusti"]) == ["Qui con ISBN"] && r["doppi"].as_array().unwrap().len() == 1 && r["doppi"][0]["volte"] == 3 && r["doppi"][0]["titolo"] == "Qui con ISBN", "{r}");
    // the label written on one copy names that copy, wherever the others are
    let r = check(json!(["Rosso 7"]));
    assert!(titles(&r["fuori_posto"]) == ["Due copie"] && titles(&r["mancanti"]).len() == 3, "{r}");
    assert_eq!(l.no("POST", "/api/shelves/999/check", json!({ "codici": [] })).0, 404);
}

#[test]
fn checking_a_shelf_changes_nothing_until_it_is_concluded() {
    let (l, [s, o], [a, _, two, _]) = checked();
    let before = (l.file("/api/export/json"), l.get("/api/shelves"));
    l.post(&format!("/api/shelves/{s}/check"), json!({ "codici": ["9788807900389", "9788806219352", "boh"] }));
    assert!(l.get("/api/shelves") == before.1 && l.get(&format!("/api/shelves/{s}")).get("riscontro_il").is_none());
    assert_eq!(l.file("/api/export/json").len(), before.0.len());
    // on loan, lost: said apart, and what is lost is not looked for again
    let who = l.post("/api/people", json!({ "nome": "Marta" }))["id"].as_i64().unwrap();
    l.post("/api/loans", json!({ "libro_id": a, "persona_id": who }));
    let r = l.post(&format!("/api/shelves/{s}/check"), json!({ "codici": [] }));
    let lent = r["mancanti"].as_array().unwrap().iter().find(|x| x["libro_id"] == a).unwrap();
    assert!(lent["persona"] == "Marta" && !lent["prestito"].is_null() && r["conti"]["mancanti"] == 2 && r["conti"]["in_prestito"] == 1, "{r}");
    let k = l.get(&format!("/api/books/{two}"))["esemplari"][0]["id"].as_i64().unwrap();
    l.put(&format!("/api/exemplars/{k}"), json!({ "stato": "persa" }));
    let r = l.post(&format!("/api/shelves/{s}/check"), json!({ "codici": [] }));
    assert_eq!(titles(&r["mancanti"]), ["Qui con ISBN", "Qui senza codice"]);
    // concluding writes the day and the counts on the place, and gives what was there before
    let r = l.put(&format!("/api/shelves/{s}/check"), json!({ "codici": ["9788806219352"] }));
    let today = r["riscontro_il"].as_str().unwrap().to_string();
    assert!(today.len() == 10 && r["prima"] == json!({ "riscontro_il": null, "riscontro_esito": null }), "{r}");
    let p = l.get(&format!("/api/shelves/{s}"));
    assert_eq!((p["riscontro_il"].as_str(), serde_json::from_str::<Value>(p["riscontro_esito"].as_str().unwrap()).unwrap()), (Some(today.as_str()), json!({ "giusti": 0, "mancanti": 1, "in_prestito": 1, "fuori_posto": 1, "sconosciuti": 0, "doppi": 0 })));
    assert!(l.get("/api/shelves")["items"].as_array().unwrap().iter().any(|x| x["id"] == s && x["riscontro_il"] == today.as_str()));
    assert!(l.get(&format!("/api/shelves/{o}")).get("riscontro_il").is_none());
    // and it can be taken back
    l.put(&format!("/api/shelves/{s}/check"), json!({ "ripristina": r["prima"] }));
    assert!(l.get(&format!("/api/shelves/{s}")).get("riscontro_il").is_none());
    l.put(&format!("/api/shelves/{s}/check"), json!({ "ripristina": { "riscontro_il": "2026-01-03", "riscontro_esito": "{\"giusti\":41}" } }));
    assert_eq!(l.get(&format!("/api/shelves/{s}"))["riscontro_il"], "2026-01-03");
    l.put(&format!("/api/shelves/{s}/check"), json!({ "ripristina": { "riscontro_il": "ieri", "riscontro_esito": "<b>" } }));
    assert!(l.get(&format!("/api/shelves/{s}")).get("riscontro_il").is_none());
}

#[test]
fn a_room_is_checked_with_all_that_stands_inside_it() {
    let (l, [_, r, c, s, x], [boxed, shelved]) = house();
    let got = l.post(&format!("/api/shelves/{r}/check"), json!({ "codici": [format!("LIB-{boxed:06}")] }));
    assert_eq!((titles(&got["giusti"]), titles(&got["mancanti"])), (vec!["Nella scatola"], vec!["Sulla mensola"]));
    // read at the shelf, what lies in the box on it is in its place
    let got = l.post(&format!("/api/shelves/{s}/check"), json!({ "codici": [format!("LIB-{boxed:06}"), format!("LIB-{shelved:06}")] }));
    assert_eq!(got["conti"]["giusti"], 2);
    // read at the box, what stands on the shelf is out of place
    let got = l.post(&format!("/api/shelves/{x}/check"), json!({ "codici": [format!("LIB-{shelved:06}")] }));
    assert!(titles(&got["fuori_posto"]) == ["Sulla mensola"] && titles(&got["mancanti"]) == ["Nella scatola"], "{got}");
    let _ = c;
}
