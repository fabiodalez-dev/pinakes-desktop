mod common;
use common::*;
use serde_json::{json, Value};

const RANGE: &str = "/api/stats/review?dal=2024-02-01&al=2024-02-29";

#[test]
fn period_has_inclusive_dates_distinct_titles_and_no_private_text() {
    let l = lib();
    for query in [
        "",
        "?dal=2024-02-30&al=2024-03-01",
        "?dal=2024-03-01&al=2024-02-01",
    ] {
        assert_eq!(
            l.no("GET", &format!("/api/stats/review{query}"), Value::Null)
                .0,
            422
        );
    }
    let b = l.book(json!({"titolo":"Lettura","data_acquisizione":"2024-02-01"}));
    for d in ["2024-02-01", "2024-02-29", "2024-03-01"] {
        l.post(
            &format!("/api/books/{b}/readings"),
            json!({"fine":d,"nota":"privata"}),
        );
    }
    l.post(
        &format!("/api/books/{b}/sessions"),
        json!({"giorno":"2024-02-10","minuti":18,"pagine":10}),
    );
    for (flag, text) in [(0, "privata"), (1, "parole")] {
        l.post(
            &format!("/api/books/{b}/notes"),
            json!({"testo":text,"quando":"2024-02-16","citazione":flag}),
        );
    }
    l.book(json!({"titolo":"Disco","tipo_media":"disco","data_acquisizione":"2024-02-28"}));
    l.book(json!({"titolo":"Desiderio","is_desiderata":1,"data_acquisizione":"2024-02-28"}));
    assert_eq!(
        l.get("/api/browse/quotes?q=parole&conta=1"),
        json!({"total":1})
    );
    assert_eq!(
        l.get("/api/browse/quotes?q=privata&conta=1"),
        json!({"total":0})
    );
    let before = l.get(RANGE);
    assert_eq!(
        before["totali"],
        json!({"titoli":1,"letture":2,"arrivi":2,"minuti":18,"pagine":10})
    );
    assert_eq!(before["letti"][0]["volte"], 2);
    assert_eq!(before["citazioni"][0]["testo"], "parole");
    assert!(!before.to_string().contains("privata"));
    assert_eq!(
        l.get(&format!("{RANGE}&media=libro"))["arrivi"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let summary = l.get(&format!("{RANGE}&solo_totali=1"));
    assert_eq!(summary, json!({"totali":before["totali"]}));
    let reader = l.post("/api/readers", json!({"nome":"Anna"}));
    l.put("/api/readers/now", json!({"id":reader["id"]}));
    assert_eq!(
        l.get("/api/browse/quotes?q=parole&conta=1"),
        json!({"total":0})
    );
    let other = l.get(RANGE);
    assert_eq!(other["totali"]["letture"], 0);
    assert_eq!(other["totali"]["minuti"], 0);
    assert_eq!(other["citazioni"], json!([]));
    l.put("/api/readers/now", json!({"id":null}));
    l.put(&format!("/api/books/{b}"), json!({"non_pubblicare":1}));
    let after = l.get(RANGE);
    assert_eq!(after["letti"], json!([]));
    assert_eq!(after["citazioni"], json!([]));
    assert_eq!(after["totali"]["arrivi"], 1);
    assert_eq!(after["totali"]["pagine"], 0);
}
