//! The port must answer exactly what the PHP code of Pinakes answers (tools/golden.php).
use pinakes_core::*;
use serde_json::{json, Value};

fn check(d: &Value, key: &str, f: impl Fn(&str) -> Value) {
    let rows = d[key].as_array().unwrap_or_else(|| panic!("no {key}"));
    assert!(!rows.is_empty());
    let bad: Vec<String> = rows
        .iter()
        // PHP's `$` also matches before a final newline, so DeweyValidator accepts "823\n".
        // That is a defect in the original; the port rejects it (see dewey_trailing_newline).
        .filter(|r| !(key.starts_with("dewey") && r[0] == "823\n"))
        .filter_map(|r| {
            let input = r[0].as_str().unwrap();
            let got = f(input);
            (got != r[1]).then(|| format!("{key}({input:?}) = {got}, PHP says {}", r[1]))
        })
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

fn data() -> Value {
    serde_json::from_str(include_str!("golden.json")).unwrap()
}

macro_rules! golden { ($($name:ident => $f:expr;)*) => { $(#[test] fn $name() { check(&data(), stringify!($name), $f); })* } }

golden! {
    isbn_clean => |s| json!(isbn::clean(s));
    isbn_valid10 => |s| json!(isbn::is_isbn10(s));
    isbn_valid13 => |s| json!(isbn::is_isbn13(s));
    isbn_to13 => |s| json!(isbn::to13(s));
    isbn_to10 => |s| json!(isbn::to10(s));
    isbn_variants => |s| json!(isbn::variants(s));
    isbn_typed => |s| json!(isbn::typed(s));
    csv_isbn => |s| json!(isbn::normalize(s));
    csv_ean => |s| json!(isbn::normalize_ean(s));
    author_normalize => |s| json!(names::normalize(s));
    author_search => |s| json!(names::search_form(s));
    author_invert => |s| json!(names::invert(s));
    tokenize => |s| json!(search::tokenize(s));
    parse_filter => |s| json!(search::parse_filter(s));
    media_normalize => |s| json!(media::normalize(s));
    media_infer => |s| json!(media::infer(s));
    place => |s| json!(text::clean_place(s));
    edition => |s| json!(text::clean_edition(s));
    plain => |s| json!(text::html_to_plain(s));
    dewey_valid => |s| json!(dewey::is_valid(s));
    dewey_level => |s| json!(dewey::level(s));
    dewey_parent => |s| json!(dewey::parent(s));
}

#[test]
fn author_display_and_match() {
    let d = data();
    for r in d["author_display"].as_array().unwrap() {
        assert_eq!(json!(names::display(r[0][0].as_str().unwrap(), r[0][1].as_str().unwrap())), r[1], "{}", r[0]);
    }
    for r in d["author_match"].as_array().unwrap() {
        assert_eq!(json!(names::same(r[0][0].as_str().unwrap(), r[0][1].as_str().unwrap())), r[1], "{}", r[0]);
    }
}

#[test]
fn dewey_trailing_newline() {
    assert!(!dewey::is_valid("823\n"));
}

#[test]
fn csv_prices() {
    for r in data()["csv_price"].as_array().unwrap() {
        let got = catalog::price(r[0].as_str().unwrap());
        match r[1].as_object() {
            // PHP throws: the row is refused
            Some(_) => assert!(got.is_err(), "{r}"),
            None if r[1].is_string() => assert!(got.is_err(), "{r}"),
            None => assert_eq!(got.unwrap(), r[1].as_f64(), "{r}"),
        }
    }
}

#[test]
fn csv_header_names() {
    for r in data()["csv_headers"].as_array().unwrap() {
        let h = exchange::header(r[0].as_str().unwrap());
        if let Some(want) = r[1].as_str() {
            assert_eq!(h, want, "{r}");
        }
    }
}
