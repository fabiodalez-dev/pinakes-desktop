//! Port of App\Support\IsbnFormatter and of the EAN rules of the CSV importer.
use crate::re;

pub fn clean(s: &str) -> String {
    let c: String = s.to_uppercase().chars().filter(|c| c.is_ascii_digit() || *c == 'X').collect();
    if c.len() > 1 && c.contains('X') {
        let (head, last) = c.split_at(c.len() - 1);
        return head.replace('X', "") + last;
    }
    c
}

fn digits(s: &str) -> Vec<u32> {
    s.chars().map(|c| if c == 'X' { 10 } else { c.to_digit(10).unwrap_or(99) }).collect()
}

fn check13(d: &[u32]) -> u32 {
    let s: u32 = d.iter().take(12).enumerate().map(|(i, x)| x * if i % 2 == 0 { 1 } else { 3 }).sum();
    (10 - s % 10) % 10
}

pub fn is_isbn10(s: &str) -> bool {
    let c = clean(s);
    if c.len() != 10 || c[..9].contains('X') {
        return false;
    }
    digits(&c).iter().enumerate().map(|(i, x)| x * (10 - i as u32)).sum::<u32>() % 11 == 0
}

pub fn is_isbn13(s: &str) -> bool {
    let c = clean(s);
    c.len() == 13 && !c.contains('X') && { let d = digits(&c); check13(&d) == d[12] }
}

pub fn is_valid(s: &str) -> bool {
    is_isbn10(s) || is_isbn13(s)
}

pub fn to13(s: &str) -> Option<String> {
    let c = clean(s);
    if !is_isbn10(&c) {
        return None;
    }
    let base = format!("978{}", &c[..9]);
    let k = check13(&digits(&base));
    Some(format!("{base}{k}"))
}

pub fn to10(s: &str) -> Option<String> {
    let c = clean(s);
    if !is_isbn13(&c) || !c.starts_with("978") {
        return None;
    }
    let base = &c[3..12];
    let sum: u32 = digits(base).iter().enumerate().map(|(i, x)| x * (10 - i as u32)).sum();
    let k = (11 - sum % 11) % 11;
    Some(format!("{base}{}", if k == 10 { "X".into() } else { k.to_string() }))
}

/// (isbn10, isbn13) of a book number; both None when the input is not a book ISBN.
/// A 13-digit EAN outside 978/979 is a product barcode, never an ISBN.
pub fn variants(input: &str) -> (Option<String>, Option<String>) {
    let s = re!(r"[-\s]").replace_all(input, "").to_uppercase();
    if !re!(r"\A(?:[0-9]{9}[0-9X]|97[89][0-9]{10})\z").is_match(&s) {
        return (None, None);
    }
    if s.len() == 10 && is_isbn10(&s) {
        let t = to13(&s);
        (Some(s), t)
    } else if s.len() == 13 && is_isbn13(&s) {
        (to10(&s), Some(s))
    } else {
        (None, None)
    }
}

/// An ISBN as people type it: "ISBN-13: 978 88 07 90038 9", dots, Unicode dashes.
pub fn typed(input: &str) -> Option<String> {
    let s = re!(r"(?i)\A[\s\x{A0}]*ISBN(?:-?1[03])?[\s\x{A0}]*:?").replace(input, "");
    let s = re!(r"[\p{Pd}\p{Z}\s.\x{AD}]").replace_all(&s, "").to_uppercase();
    (variants(&s) != (None, None)).then_some(s)
}

/// CsvImportController::normalizeIsbn
pub fn normalize(s: &str) -> Option<String> {
    let c: String = s.to_uppercase().chars().filter(|c| c.is_ascii_digit() || *c == 'X').collect();
    ((c.len() == 10 || c.len() == 13) && is_valid(&c)).then_some(c)
}

/// CsvImportController::normalizeEan: only space and dash are separators; UPC-A gains a zero.
pub fn normalize_ean(s: &str) -> Option<String> {
    let mut c = s.replace([' ', '-'], "");
    if c.is_empty() || !c.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if c.len() == 12 {
        c.insert(0, '0');
    }
    if c.len() != 13 {
        return None;
    }
    let d = digits(&c);
    (check13(&d) == d[12]).then_some(c)
}
