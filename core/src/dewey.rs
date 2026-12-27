//! Dewey notation rules (DeweyValidator) and the bundled classification trees.
use serde::Serialize;
use std::collections::BTreeMap;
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

#[derive(Serialize, Clone, Debug)]
pub struct Entry {
    pub code: String,
    pub name: String,
}

struct Index {
    entries: Vec<Entry>,
    children: BTreeMap<String, Vec<usize>>,
}

impl Index {
    fn load(json: &str) -> Self {
        let names: BTreeMap<String, String> = serde_json::from_str(json).expect("bundled Dewey data");
        let mut children = BTreeMap::<String, Vec<usize>>::new();
        for (i, code) in names.keys().enumerate() {
            // Some decimal subdivisions omit intermediate levels in the abridged tables.
            let ancestor = chain(code).into_iter().rev().skip(1).find(|c| names.contains_key(c));
            children.entry(ancestor.unwrap_or_default()).or_default().push(i);
        }
        let entries = names.into_iter().map(|(code, name)| Entry { code, name }).collect();
        Self { entries, children }
    }
}

fn index(locale: &str) -> &'static Index {
    macro_rules! table {
        ($lang:literal) => {{
            static INDEX: OnceLock<Index> = OnceLock::new();
            INDEX.get_or_init(|| Index::load(include_str!(concat!("../data/dewey_", $lang, ".json"))))
        }};
    }
    match locale.split(['-', '_']).next().unwrap_or_default() {
        "it" | "" => table!("it"),
        "fr" => table!("fr"),
        "es" => table!("es"),
        "de" => table!("de"),
        "ar" => table!("ar"),
        "zh" => table!("zh"),
        "ca" => table!("ca"),
        "da" => table!("da"),
        _ => table!("en"),
    }
}

pub fn entries(locale: &str) -> &'static [Entry] {
    &index(locale).entries
}

pub fn name(code: &str, locale: &str) -> Option<String> {
    let list = entries(locale);
    list.binary_search_by_key(&code, |e| e.code.as_str()).ok().map(|i| list[i].name.clone())
}

/// Only decorate the detail response. Names are never stored in the catalogue.
pub(crate) fn with_name(c: &rusqlite::Connection, mut item: serde_json::Value) -> crate::Res<serde_json::Value> {
    if let Some(code) = item["classificazione_dewey"].as_str() {
        let lang = crate::db::setting(c, "lingua")?.unwrap_or_default();
        if let Some(label) = name(code, &lang) {
            item["dewey_nome"] = label.into();
        }
    }
    Ok(item)
}

/// What stands right under a code; the ten classes under none.
pub fn inside(code: &str, locale: &str) -> Vec<Entry> {
    let idx = index(locale);
    idx.children.get(code).into_iter().flatten().map(|&i| idx.entries[i].clone()).collect()
}

pub fn search(q: &str, locale: &str) -> Vec<Entry> {
    let f = crate::text::fold(crate::text::trim(q));
    let t = crate::search::terms(q);
    if f.is_empty() {
        return inside("", locale);
    }
    entries(locale).iter().filter(|e| e.code.starts_with(&f) || (!t.is_empty() && crate::search::matches(&e.name, &crate::text::fold(&e.name), &t))).take(40).cloned().collect()
}
