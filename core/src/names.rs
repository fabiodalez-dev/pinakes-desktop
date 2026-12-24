//! Port of AuthorNormalizer and AuthorName.
use crate::{re, search, text};

const PARTICLES: [&str; 15] = ["de", "del", "della", "dei", "degli", "di", "da", "von", "van", "der", "den", "la", "le", "du", "des"];

pub fn normalize(name: &str) -> String {
    if let Some(q) = search::quoted_value(name) {
        let inner = normalize(&q);
        return if inner.is_empty() { String::new() } else { format!("\"{inner}\"") };
    }
    let mut n = text::trim(name).to_string();
    if n.is_empty() {
        return n;
    }
    n = text::trim(&re!(r"<[^>]+>").replace_all(&n, "")).to_string();
    if let Some((s, f)) = n.clone().split_once(',') {
        let (s, f) = (text::trim(s), text::trim(f));
        if !s.is_empty() && !f.is_empty() {
            n = format!("{f} {s}");
        }
    }
    n = re!(r"(?-u:\s)+").replace_all(&n, " ").into_owned();
    if n == n.to_uppercase() && n.chars().count() > 3 {
        n = n
            .to_lowercase()
            .split(' ')
            .enumerate()
            .map(|(i, w)| if i > 0 && PARTICLES.contains(&w) { w.to_string() } else { text::title_case(w) })
            .collect::<Vec<_>>()
            .join(" ");
    }
    text::trim(&n).to_string()
}

pub fn unquoted(name: &str) -> String {
    normalize(&search::quoted_value(name).unwrap_or_else(|| name.to_string()))
}

pub fn search_form(name: &str) -> String {
    let n = unquoted(name).to_lowercase();
    let mut out = String::new();
    for c in n.chars() {
        let r = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ñ' => "n",
            'ç' => "c",
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(r);
    }
    text::trim(&re!(r"(?-u:\s)+").replace_all(&out, " ")).to_string()
}

/// Same person regardless of word order, case and accents.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (search_form(a), search_form(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let sorted = |s: &str| {
        let mut v: Vec<String> = s.split(' ').map(String::from).collect();
        v.sort();
        v
    };
    a == b || sorted(&a) == sorted(&b)
}

pub fn display(nome: &str, pseudonimo: &str) -> String {
    let (n, p) = (nome.trim_matches(' '), pseudonimo.trim_matches(' '));
    if !p.is_empty() && p != n {
        return if n.is_empty() { p.into() } else { format!("{p} ({n})") };
    }
    if n.is_empty() { p.into() } else { n.into() }
}

/// "Umberto Eco" -> "Eco, Umberto"
pub fn invert(name: &str) -> String {
    let n = text::collapse(name);
    if n.is_empty() || n.contains(',') {
        return n;
    }
    match n.rfind(' ') {
        Some(p) => format!("{}, {}", &n[p + 1..], &n[..p]),
        None => n,
    }
}

/// Splits a cell holding several names; ';' and '|' separate, a comma never does.
pub fn split(cell: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in text::decode_entities(cell).split([';', '|']) {
        let p = text::collapse(p);
        if p.contains(char::is_alphanumeric) && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}
