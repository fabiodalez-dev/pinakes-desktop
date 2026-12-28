//! From a wish to a purchase (ordered, on its way, arrived), and what is spent month by month against what was meant to be.
mod common;
use common::*;
use chrono::{Datelike, Duration, Local};
use serde_json::{json, Value};

fn day(n: i64) -> String { (Local::now().date_naive() + Duration::days(n)).to_string() }
fn order(l: &Lib, id: i64, b: Value) -> Value { l.put(&format!("/api/books/{id}/order"), b) }
fn ids(l: &Lib, q: &str) -> Vec<i64> { l.get(&format!("/api/books?{q}"))["items"].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).collect() }

#[test]
fn a_wish_is_ordered_is_on_its_way_and_arrives() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1, "prezzo": 9 }));
    let plain = l.get(&format!("/api/books/{w}/order"));
    assert!(plain["acquisto"] == "" && plain["ordinato_il"].is_null() && plain["atteso_il"].is_null() && plain["in_ritardo"] == false, "{plain}");
    // «Ordinato…»: the shop and the price are of the record, the rest of the order
    let o = order(&l, w, json!({ "acquisto": "ordinato", "from_where": "Libreria Centrale", "prezzo": "12,50", "ordinato_il": day(-3), "atteso_il": day(4), "nota_ordine": "N. 123" }));
    assert!(o["acquisto"] == "ordinato" && o["ordinato_il"] == day(-3) && o["atteso_il"] == day(4) && o["nota_ordine"] == "N. 123" && o["from_where"] == "Libreria Centrale" && o["prezzo"] == 12.5 && o["in_ritardo"] == false, "{o}");
    let b = l.get(&format!("/api/books/{w}"));
    assert!(b["is_desiderata"] == 1 && b["from_where"] == "Libreria Centrale" && b["prezzo"] == 12.5 && b["copie_totali"] == 0, "{b}");
    // «In arrivo», one step further: what is not said stays
    let o = order(&l, w, json!({ "acquisto": "in_arrivo" }));
    assert!(o["acquisto"] == "in_arrivo" && o["ordinato_il"] == day(-3) && o["atteso_il"] == day(4) && o["nota_ordine"] == "N. 123", "{o}");
    // the day it is expected can be put right, and one gone by is late
    assert_eq!(order(&l, w, json!({ "atteso_il": day(-1) }))["in_ritardo"], true);
    order(&l, w, json!({ "atteso_il": day(2) }));
    // «È arrivato»: it is of the collection, with the shop, the price and the day it was ordered; nothing is on its way any more
    l.put(&format!("/api/books/{w}"), json!({ "is_desiderata": 0, "data_acquisizione": day(0) }));
    let b = l.get(&format!("/api/books/{w}"));
    assert!(b["is_desiderata"] == 0 && b["copie_totali"] == 1 && b["from_where"] == "Libreria Centrale" && b["prezzo"] == 12.5 && b["data_acquisizione"] == day(0), "{b}");
    let o = l.get(&format!("/api/books/{w}/order"));
    assert!(o["acquisto"] == "" && o["atteso_il"].is_null() && o["ordinato_il"] == day(-3) && o["nota_ordine"] == "N. 123" && o["in_ritardo"] == false, "{o}");
    // taken back: a wish again, on its way as before
    l.put(&format!("/api/books/{w}"), json!({ "is_desiderata": 1, "data_acquisizione": null }));
    let o = order(&l, w, json!({ "acquisto": "in_arrivo", "atteso_il": day(2) }));
    assert!(o["acquisto"] == "in_arrivo" && o["atteso_il"] == day(2) && o["ordinato_il"] == day(-3), "{o}");
    // the order is cancelled: a plain wish, which keeps its shop and its price
    let o = order(&l, w, json!({ "acquisto": "", "ordinato_il": null, "atteso_il": null, "nota_ordine": null }));
    assert!(o["acquisto"] == "" && o["ordinato_il"].is_null() && o["atteso_il"].is_null() && o["nota_ordine"].is_null() && o["from_where"] == "Libreria Centrale", "{o}");
}

#[test]
fn what_an_order_may_say() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Baudolino", "is_desiderata": 1 }));
    let mine = l.book(json!({ "titolo": "Già mio" }));
    let no = |id: i64, b: Value| l.call("PUT", &format!("/api/books/{id}/order"), b);
    assert_eq!(no(w, json!({ "acquisto": "spedito" })).0, 422);
    let (s, v) = no(w, json!({ "acquisto": "ordinato", "ordinato_il": "ieri" }));
    assert!(s == 422 && v["data"]["field"] == "ordinato_il", "{v}");
    let (s, v) = no(w, json!({ "acquisto": "ordinato", "ordinato_il": "2031-03-10", "atteso_il": "2031-03-01" }));
    assert!(s == 422 && v["data"]["field"] == "atteso_il", "{v}");
    assert_eq!(no(w, json!({ "acquisto": "ordinato", "prezzo": "molto" })).0, 422);
    assert_eq!(l.get(&format!("/api/books/{w}/order"))["acquisto"], "", "a refusal changes nothing");
    let (s, v) = no(mine, json!({ "acquisto": "ordinato" }));
    assert!(s == 409 && v["error"].as_str().unwrap().contains("desiderio"), "{v}");
    assert_eq!(no(999, json!({ "acquisto": "ordinato" })).0, 404);
    // the day of the order is today when nobody says it
    assert_eq!(order(&l, w, json!({ "acquisto": "ordinato" }))["ordinato_il"], day(0));
    // nothing of it in the record itself: the answers of the lists stay as they were
    assert!(l.get(&format!("/api/books/{w}")).get("acquisto").is_none());
}

#[test]
fn the_wishes_are_filtered_by_their_order_and_the_soonest_comes_first() {
    let l = lib();
    let wish = |t: &str| l.book(json!({ "titolo": t, "is_desiderata": 1, "prezzo": 10 }));
    let (plain, far, near, late, sent) = (wish("Solo desiderato"), wish("Tra un mese"), wish("Tra poco"), wish("In ritardo"), wish("Spedito"));
    order(&l, far, json!({ "acquisto": "ordinato", "atteso_il": day(30), "from_where": "Libreria Centrale" }));
    order(&l, near, json!({ "acquisto": "ordinato", "atteso_il": day(2), "from_where": "libreria centrale" }));
    order(&l, late, json!({ "acquisto": "ordinato", "ordinato_il": day(-20), "atteso_il": day(-5), "from_where": "Mercatino" }));
    order(&l, sent, json!({ "acquisto": "in_arrivo", "prezzo": "4,50" }));
    assert_eq!(ids(&l, "desiderata=1").len(), 5);
    // what is expected first, first; what says no day, last
    assert_eq!(ids(&l, "desiderata=1&acquisto=ordinato"), [late, near, far]);
    assert_eq!(ids(&l, "desiderata=1&acquisto=in_arrivo"), [sent]);
    assert_eq!(ids(&l, "desiderata=1&acquisto=tutti"), [late, near, far, sent]);
    assert_eq!(ids(&l, "desiderata=1&acquisto=ritardo"), [late]);
    // an order that is asked for is still the one of the person
    assert_eq!(ids(&l, "desiderata=1&acquisto=ordinato&sort=titolo&dir=desc"), [far, near, late]);
    assert_eq!(l.no("GET", "/api/books?acquisto=boh", Value::Null).0, 422);
    // the list of the orders: each with its state, and what they add up to
    let v = l.get("/api/orders");
    assert!(v["ordinati"] == 3 && v["in_arrivo"] == 1 && v["in_ritardo"] == 1 && v["n"] == 4 && v["impegnato"] == 34.5, "{v}");
    let of = |id: i64| v["items"].as_array().unwrap().iter().find(|x| x["id"] == id).cloned().unwrap_or(Value::Null);
    assert!(of(plain).is_null() && of(late)["in_ritardo"] == true && of(near)["in_ritardo"] == false && of(sent)["acquisto"] == "in_arrivo" && of(far)["atteso_il"] == day(30) && of(far)["titolo"] == "Tra un mese", "{v}");
    // the shops already used, the most used first, each once
    assert_eq!(v["negozi"], json!(["Libreria Centrale", "Mercatino"]));
    // what goes in the bin is on its way no more
    l.del(&format!("/api/books/{late}"));
    let v = l.get("/api/orders");
    assert!(v["in_ritardo"] == 0 && v["n"] == 3 && v["impegnato"] == 24.5, "{v}");
}

#[test]
fn the_budgets_are_amounts_of_the_library() {
    let l = lib();
    let v = l.put("/api/settings", json!({ "budget_mese": "100", "budget_anno": "1.000,50" }));
    assert!(v["budget_mese"] == "100" && v["budget_anno"] == "1.000,50", "{v}");
    let b = l.get("/api/stats/budget");
    assert!(b["budget_mese"] == 100.0 && b["budget_anno"] == 1000.5 && b["anno"] == Local::now().year(), "{b}");
    for bad in ["tanto", "-5"] { assert_eq!(l.no("PUT", "/api/settings", json!({ "budget_mese": bad })).0, 422, "{bad}"); }
    l.put("/api/settings", json!({ "budget_mese": "" }));
    assert!(l.get("/api/stats/budget")["budget_mese"].is_null());
    // they go where the library goes: not among what stays with this computer
    assert!(!pinakes_core::exchange::KEYS.contains("budget"));
}

/// What entered in a month, by the day it was bought: each copy counts, a wish does not until it arrives, the bin does
/// not, what left since does.
#[test]
fn what_was_spent_month_by_month_and_where() {
    let l = lib();
    let add = |b: Value| l.book(b);
    add(json!({ "titolo": "Gennaio", "prezzo": 10, "data_acquisizione": "2025-01-15", "from_where": "Libreria Centrale" }));
    let two = add(json!({ "titolo": "Due copie", "prezzo": 20, "data_acquisizione": "2025-01-31", "copie_totali": 2, "from_where": "libreria centrale" }));
    let k = l.get(&format!("/api/books/{two}"))["esemplari"].clone();
    l.put(&format!("/api/exemplars/{}", k[1]["id"]), json!({ "prezzo": "5,50" }));
    add(json!({ "titolo": "Disco di marzo", "tipo_media": "disco", "prezzo": 30, "data_acquisizione": "2025-03-01", "from_where": "Mercatino" }));
    add(json!({ "titolo": "Regalo", "data_acquisizione": "2025-03-02" }));
    let wish = add(json!({ "titolo": "Desiderio", "is_desiderata": 1, "prezzo": 99 }));
    let thrown = add(json!({ "titolo": "Buttato", "prezzo": 50, "data_acquisizione": "2025-03-03" }));
    l.del(&format!("/api/books/{thrown}"));
    let sold = add(json!({ "titolo": "Venduto", "prezzo": 8, "data_acquisizione": "2025-03-04", "from_where": "Mercatino" }));
    l.post(&format!("/api/books/{sold}/leave"), json!({ "motivo": "venduto", "giorno": "2025-06-01", "prezzo": 3 }));
    add(json!({ "titolo": "Altro anno", "prezzo": 7, "data_acquisizione": "2024-12-31" }));
    add(json!({ "titolo": "Senza negozio", "prezzo": 1, "data_acquisizione": "2025-12-31" }));
    l.put("/api/settings", json!({ "budget_mese": "30", "budget_anno": "60" }));

    let v = l.get("/api/stats/budget?anno=2025");
    let months = v["mesi"].as_array().unwrap();
    assert_eq!(months.iter().map(|m| m["nome"].as_str().unwrap()).collect::<Vec<_>>(), (1..=12).map(|m| format!("2025-{m:02}")).collect::<Vec<_>>());
    let spent: Vec<f64> = months.iter().map(|m| m["speso"].as_f64().unwrap()).collect();
    assert_eq!(spent, [35.5, 0.0, 38.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(months.iter().map(|m| m["n"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(months[2]["q"], json!({ "entrati_da": "2025-03-01", "entrati_a": "2025-03-31", "con_prezzo": 1 }));
    let t = &v["totali"];
    assert!(t["speso"] == 74.5 && t["n"] == 4 && t["usciti"] == 8.0 && t["q"] == json!({ "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1 }), "{t}");
    assert!(v["budget_mese"] == 30.0 && v["budget_anno"] == 60.0 && v["anno"] == 2025, "{v}");
    // where: the same shop however it was written, the largest first, and what says no shop at the end
    assert_eq!(v["negozi"]["righe"], json!([
        { "nome": "Mercatino", "n": 1, "speso": 38.0, "q": { "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1, "negozio": "Mercatino" } },
        { "nome": "Libreria Centrale", "n": 2, "speso": 35.5, "q": { "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1, "negozio": "Libreria Centrale" } }]));
    assert_eq!(v["negozi"]["senza"], json!({ "n": 1, "speso": 1.0, "q": { "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1, "senza_negozio": 1 } }));
    assert_eq!(v["tipi"]["righe"], json!([
        { "nome": "libro", "n": 3, "speso": 44.5, "q": { "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1, "media": "libro" } },
        { "nome": "disco", "n": 1, "speso": 30.0, "q": { "entrati_da": "2025-01-01", "entrati_a": "2025-12-31", "con_prezzo": 1, "media": "disco" } }]));
    // every count is what the collection lists with the same question
    let found = |q: &Value| { let s: Vec<String> = q.as_object().unwrap().iter().map(|(k, x)| format!("{k}={}", x.as_str().map(String::from).unwrap_or_else(|| x.to_string()))).collect(); l.get(&format!("/api/books?desiderata=0&{}", s.join("&")))["total"].clone() };
    for x in months.iter().chain([t]).chain(v["negozi"]["righe"].as_array().unwrap()).chain([&v["negozi"]["senza"]]).chain(v["tipi"]["righe"].as_array().unwrap()) { assert_eq!(found(&x["q"]), x["n"], "{x}"); }
    // what came back from what left in the year
    assert_eq!(v["ricavato"], json!({ "n": 1, "ricavato": 3.0, "q": { "anno": 2025 } }));
    // the years there is something to say of, and this one
    let mut years = vec![2024, 2025, Local::now().year()]; years.sort(); years.dedup(); years.reverse();
    assert_eq!(v["anni"], json!(years));

    // one copy of the two leaves: what it had cost was spent all the same
    l.post(&format!("/api/books/{two}/leave"), json!({ "motivo": "donato", "giorno": "2025-09-09" }));
    let v = l.get("/api/stats/budget?anno=2025");
    assert!(v["mesi"][0]["speso"] == 35.5 && v["totali"]["speso"] == 74.5 && v["totali"]["usciti"] == 13.5, "{v}");
    // the wish arrives: it is spent the day it comes
    l.put(&format!("/api/books/{wish}"), json!({ "is_desiderata": 0, "data_acquisizione": "2025-02-02" }));
    assert_eq!(l.get("/api/stats/budget?anno=2025")["mesi"][1]["speso"], 99.0);
    assert_eq!(l.get("/api/stats/budget?anno=2024")["totali"]["speso"], 7.0);
    assert_eq!(l.no("GET", "/api/stats/budget?anno=x", Value::Null).0, 422);
}

#[test]
fn what_is_committed_and_what_each_thing_read_cost() {
    let l = lib();
    let read = |t: &str, price: Value, end: &str| { let b = l.book(json!({ "titolo": t, "prezzo": price, "data_acquisizione": "2024-06-01" })); l.post(&format!("/api/books/{b}/readings"), json!({ "inizio": end, "fine": end })); b };
    read("Letto caro", json!(20), "2025-02-01");
    let twice = read("Letto due volte", json!(10), "2025-03-01");
    l.post(&format!("/api/books/{twice}/readings"), json!({ "inizio": "2025-05-01", "fine": "2025-06-01" }));
    read("Letto in regalo", Value::Null, "2025-04-01");
    read("Letto un altro anno", json!(50), "2024-07-01");
    let v = l.get("/api/stats/budget?anno=2025");
    // three things finished in the year, thirty spent on them
    assert_eq!(v["letti"], json!({ "n": 3, "speso": 30.0, "per_letto": 10.0 }));
    assert!(l.get("/api/stats/budget?anno=2023")["letti"]["per_letto"].is_null());
    // the orders not yet arrived, whatever the year looked at
    for (t, price, state) in [("Ordinato", json!(12.5), "ordinato"), ("In viaggio", json!(7.5), "in_arrivo"), ("Senza prezzo", Value::Null, "ordinato")] {
        let w = l.book(json!({ "titolo": t, "is_desiderata": 1, "prezzo": price }));
        order(&l, w, json!({ "acquisto": state, "ordinato_il": day(-9), "atteso_il": day(-1) }));
    }
    l.book(json!({ "titolo": "Solo un desiderio", "is_desiderata": 1, "prezzo": 500 }));
    for y in ["2025", "2023"] {
        assert_eq!(l.get(&format!("/api/stats/budget?anno={y}"))["ordini"], json!({ "n": 3, "ordinati": 2, "in_arrivo": 1, "in_ritardo": 3, "impegnato": 20.0 }), "{y}");
    }
}
