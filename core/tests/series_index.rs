//! Reduced responses for two real series. Run without internet.
mod common;
use common::*;
use serde_json::json;

#[test]
fn wikidata_fills_the_index_and_wishes_but_never_overwrites_corrections() {
    let l = lib();
    let b = l.book(
        json!({"titolo":"Il barone rampante","collana":"I nostri antenati","numero_serie":"2"}),
    );
    let path = "/api/series/1/index";
    let r = l.post(path, json!({"automatico":true}));
    assert_eq!(r["salvato"], true, "{r}");
    let v = l.get("/api/series/1/inside");
    assert_eq!(v["online"]["fonte"], "Wikidata");
    assert_eq!(v["online"]["descrizione"], "Trilogia di Italo Calvino");
    assert_eq!(v["parziale"], true);
    assert_eq!(v["mancano"], json!([1, 3]));
    assert_eq!(v["titoli_mancanti"]["3"], "Il cavaliere inesistente");
    l.put(&format!("/api/books/{b}"), json!({"numero_serie":null}));
    let v = l.get("/api/series/1/inside");
    assert_eq!(v["elementi"][0]["numero_dedotto"], true);
    assert_eq!(v["mancano"], json!([1, 3]));
    assert!(l.get(&format!("/api/books/{b}"))["numero_serie"].is_null());
    let saved = l.post(path, json!({}));
    l.put(
        "/api/series/1",
        json!({"indice_volumi":"-1\n3 Titolo corretto"}),
    );
    assert_eq!(
        l.no(
            "PUT",
            path,
            json!({"versione":saved["versione"],"indice":saved["items"][0]["indice"]})
        )
        .0,
        409
    );
    assert_eq!(l.get("/api/series/1/inside")["mancano"], json!([3]));
    let w = l.post("/api/series/1/wishes", json!({"numeri":[1,2,3]}));
    assert_eq!(w["ids"].as_array().unwrap().len(), 1);
    assert_eq!(
        l.get(&format!("/api/books/{}", w["ids"][0]))["titolo"],
        "Titolo corretto"
    );
    assert_eq!(l.post(path, json!({"automatico":true}))["salvato"], false);
}

#[test]
fn conflicts_need_review_and_a_disabled_source_is_not_used() {
    let l = lib();
    l.book(json!({"titolo":"Altro","collana":"I nostri antenati","numero_serie":"2"}));
    let path = "/api/series/1/index";
    let r = l.post(path, json!({"automatico":true}));
    assert_eq!(r["salvato"], false);
    assert_eq!(r["items"][0]["conflitti"], json!([2]), "{r}");
    assert!(l.get("/api/series/1/inside")["online"].is_null());
    l.put(
        path,
        json!({"versione":r["versione"],"indice":r["items"][0]["indice"]}),
    );
    l.put("/api/settings", json!({"servizi_spenti":"wikidata"}));
    assert_eq!(l.post(path, json!({}))["items"], json!([]));
    assert_eq!(l.get("/api/series/1/inside")["online"]["numero"], 3);
    l.put(
        "/api/settings",
        json!({"servizi_spenti":"wikidata,openlibrary"}),
    );
    assert_eq!(l.post(path, json!({}))["disattivato"], true);
}

#[test]
fn open_library_uses_positions_not_result_order_or_box_sets() {
    let l = lib();
    l.book(json!({"titolo":"Harry Potter and the Goblet of Fire","collana":"Harry Potter","numero_serie":"4"}));
    let path = "/api/series/1/index";
    l.put("/api/settings", json!({"indici_automatici":"0"}));
    assert_eq!(
        l.post(path, json!({"automatico":true}))["disattivato"],
        true
    );
    l.put("/api/settings", json!({"indici_automatici":"1"}));
    let r = l.post(path, json!({"automatico":true}));
    assert_eq!(r["salvato"], true, "{r}");
    let v = l.get("/api/series/1/inside");
    assert_eq!(v["online"]["numero"], 7);
    assert_eq!(
        v["titoli_mancanti"]["6"],
        "Harry Potter and the Half-Blood Prince"
    );
    assert_eq!(v["mancano"], json!([1, 2, 3, 5, 6, 7]));
    let saved = l.post(path, json!({}));
    l.put(path, json!({"versione":saved["versione"],"scollega":true}));
    assert_eq!(l.post(path, json!({"automatico":true}))["salvato"], false);
    assert!(l.get("/api/series/1/inside")["online"].is_null());
}

#[test]
fn the_description_can_be_previewed_and_an_edit_never_loses_a_race() {
    let l = lib();
    let b = l.book(
        json!({"titolo":"Titolo di casa","isbn13":"9788806219352","descrizione":"Nota di casa"}),
    );
    let path = format!("/api/books/{b}/description");
    let r = l.get(&path);
    assert!(!r["descrizione"].as_str().unwrap().is_empty());
    assert!(r["fonte"].is_string());
    assert_eq!(r["precedente"], "Nota di casa");
    l.put(&path, r.clone());
    let saved = l.get(&format!("/api/books/{b}"));
    assert_eq!(saved["titolo"], "Titolo di casa");
    assert_eq!(saved["descrizione"], r["descrizione"]);
    assert_eq!(l.no("PUT", &path, r).0, 409);
}

#[test]
fn without_an_isbn_the_work_and_article_are_offered_if_the_author_matches() {
    let l = lib();
    let b = l.book(json!({"titolo":"La casa rossa","autori":[{"nome":"Ada Neri"}]}));
    let path = format!("/api/books/{b}/description");
    let r = l.get(&path);
    assert_eq!(r["alternative"][0]["fonte"], "Wikipedia", "{r}");
    assert!(r["descrizione"].as_str().unwrap().contains("CC BY-SA"));
    assert_eq!(r["alternative"][1]["fonte"], "Open Library", "{r}");
    assert_eq!(r["alternative"][1]["sicuro"], false);
    l.put("/api/settings", json!({"servizi_spenti":"wikidata"}));
    assert_eq!(l.get(&path)["fonte"], "Open Library");
    l.put("/api/settings", json!({"servizi_spenti":"openlibrary"}));
    assert_eq!(l.get(&path)["alternative"].as_array().unwrap().len(), 1);
    let other = l.book(json!({"titolo":"La casa rossa","autori":[{"nome":"Elia Bianchi"}]}));
    let other = l.get(&format!("/api/books/{other}/description"));
    assert!(other["descrizione"].is_null());
}
