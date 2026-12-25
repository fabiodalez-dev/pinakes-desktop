//! A list of codes pasted from anywhere.
mod common;
use common::*;
use pinakes_core::isbn::in_text;
use serde_json::json;

fn good(t: &str) -> Vec<String> { in_text(t, 100).into_iter().filter_map(|x| x.1).collect() }
fn wrong(t: &str) -> Vec<String> { in_text(t, 100).into_iter().filter(|x| x.1.is_none()).map(|x| x.0).collect() }

#[test]
fn a_code_is_found_however_it_is_written() {
    for t in ["9788807900389", "978-88-07-90038-9", "978 88 07 90038 9", "ISBN 978–88–07–90038–9.", "ISBN-13: 9788807900389", "ISBN-13 978-88-07-90038-9", "(ISBN9788807900389)", "Il nome, Feltrinelli 1980, € 12.50, 9788807900389; pp. 500", "1980 9788807900389", "500 978 88 07 90038 9 1980"] {
        assert_eq!(good(t), ["9788807900389"], "{t}");
        assert!(wrong(t).is_empty(), "{t}: {:?}", wrong(t));
    }
    assert_eq!(good("0-306-40615-2"), ["0306406152"]);
    assert_eq!(good("ISBN 80 85892 15 x and 0 306 40615 2"), ["0306406152"]);
    assert_eq!(good("080442957X, 0-8044-2957-X; 0 8044 2957 X"), ["080442957X"; 3]);
    // a record has a barcode, with twelve digits in America
    assert_eq!(good("5099749534728 074646493526"), ["5099749534728", "0074646493526"]);
}

#[test]
fn codes_one_after_the_other_are_told_apart() {
    let both = ["9788807900389", "9780306406157"];
    for t in ["9788807900389 9780306406157", "9788807900389,9780306406157", "9788807900389\n9780306406157", "9788807900389\r\n\r\n978-0-306-40615-7", "9788807900389;9780306406157", "9788807900389\t9780306406157", "978 88 07 90038 9 978 0 306 40615 7"] {
        assert_eq!(good(t), both, "{t:?}");
        assert!(wrong(t).is_empty(), "{t:?}: {:?}", wrong(t));
    }
}

#[test]
fn a_mistyped_code_is_told_and_other_numbers_are_not() {
    assert_eq!(wrong("9788807900388"), ["9788807900388"]);
    assert_eq!(wrong("978-88-07-90038-8, 978880790038"), ["978-88-07-90038-8", "978880790038"]);
    assert_eq!(wrong("ISBN 88 07 90038 1"), ["88 07 90038 1"]);
    for t in ["1980", "12.50", "2024-01-15", "tel. 06 1234 567", "pp. 300, 21 cm", "", "niente numeri", "1980 1981 1982"] {
        assert!(in_text(t, 100).is_empty(), "{t}: {:?}", in_text(t, 100));
    }
}

#[test]
fn a_list_says_what_is_new_repeated_and_already_here() {
    let l = lib();
    let a = l.post("/api/books", json!({ "titolo": "Già mio", "isbn13": "9788807900389" }));
    let r = l.post("/api/codes", json!({ "testo": "8807900386\n0306406152, 978-0-306-40615-7\n9780306406150" }));
    let of: Vec<_> = r["items"].as_array().unwrap().iter().map(|x| (x["stato"].as_str().unwrap(), x["codice"].as_str().unwrap_or(""))).collect();
    assert_eq!(of, [("posseduto", "9788807900389"), ("nuovo", "9780306406157"), ("ripetuto", "9780306406157"), ("sbagliato", "")]);
    assert_eq!(r["items"][0]["libro"]["id"], a["id"]);
    // what is in the bin is not here any more
    l.del(&format!("/api/books/{}", a["id"]));
    assert_eq!(l.post("/api/codes", json!({ "testo": "8807900386" }))["items"][0]["stato"], "nuovo");
}

#[test]
fn a_list_has_an_end() {
    let l = lib();
    assert_eq!(l.no("POST", "/api/codes", json!({ "testo": "9788807900389 ".repeat(5001) })).0, 413);
    assert_eq!(l.no("POST", "/api/codes", json!({ "testo": "x".repeat(2 * 1024 * 1024 + 1) })).0, 413);
    // digits without an end are no work without an end
    assert!(l.post("/api/codes", json!({ "testo": "1 ".repeat(500_000) }))["items"].as_array().unwrap().is_empty());
}
