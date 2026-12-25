//! Dewey notation rules (DeweyValidator) and the bundled classification trees.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub fn is_valid(c: &str) -> bool {
    crate::re!(r"\A[0-9]{3}(?:\.[0-9]{1,12})?\z").is_match(c)
}

/// 800 -> 1, 810 -> 2, 813 -> 3, then one level per decimal digit.
pub fn level(c: &str) -> Option<usize> {
    if !is_valid(c) {
        return None;
    }
    Some(match c.split_once('.') {
        Some((_, d)) => 3 + d.len(),
        None if c.ends_with("00") => 1,
        None if c.ends_with('0') => 2,
        None => 3,
    })
}

pub fn parent(c: &str) -> Option<String> {
    match level(c)? {
        1 => None,
        2 => Some(format!("{}00", &c[..1])),
        3 => Some(format!("{}0", &c[..2])),
        4 => Some(c[..3].into()),
        _ => Some(c[..c.len() - 1].into()),
    }
}

/// 135.2 -> 100, 130, 135, 135.2
pub fn chain(c: &str) -> Vec<String> {
    let mut v = vec![];
    let mut cur = is_valid(c).then(|| c.to_string());
    while let Some(x) = cur {
        cur = parent(&x);
        v.push(x);
    }
    v.reverse();
    v
}

#[derive(Deserialize)]
struct Node {
    code: String,
    name: String,
    #[serde(default)]
    children: Vec<Node>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Entry {
    pub code: String,
    pub name: String,
}

fn load(json: &str) -> Vec<Entry> {
    fn walk(n: Vec<Node>, out: &mut Vec<Entry>) {
        for x in n {
            out.push(Entry { code: x.code, name: x.name });
            walk(x.children, out);
        }
    }
    let mut v = vec![];
    walk(serde_json::from_str(json).expect("bundled dewey data"), &mut v);
    v
}

pub fn entries(locale: &str) -> &'static [Entry] {
    static IT: OnceLock<Vec<Entry>> = OnceLock::new();
    static EN: OnceLock<Vec<Entry>> = OnceLock::new();
    if locale.starts_with("it") {
        IT.get_or_init(|| load(include_str!("../data/dewey_it.json")))
    } else {
        EN.get_or_init(|| load(include_str!("../data/dewey_en.json")))
    }
}

pub fn name(code: &str, locale: &str) -> Option<String> {
    entries(locale).iter().find(|e| e.code == code).map(|e| e.name.clone())
}

/// What stands right under a code; the ten classes under none.
pub fn inside(code: &str, locale: &str) -> Vec<Entry> {
    entries(locale).iter().filter(|e| parent(&e.code).unwrap_or_default() == code && is_valid(&e.code)).cloned().collect()
}

pub fn search(q: &str, locale: &str) -> Vec<Entry> {
    let f = crate::text::fold(crate::text::trim(q));
    let t = crate::search::terms(q);
    if f.is_empty() {
        return entries(locale).iter().filter(|e| level(&e.code) == Some(1)).cloned().collect();
    }
    entries(locale).iter().filter(|e| e.code.starts_with(&f) || (!t.is_empty() && crate::search::matches(&e.name, &crate::text::fold(&e.name), &t))).take(40).cloned().collect()
}
