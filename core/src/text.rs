//! Text primitives with the exact semantics of the PHP functions Pinakes relies on.
use regex::Regex;
use std::sync::OnceLock;

#[macro_export]
macro_rules! re {
    ($s:expr) => {{
        static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex::Regex::new($s).unwrap())
    }};
}

/// PHP `trim()` with its default mask.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// `trim(preg_replace('/\s+/u', ' ', $s))`
pub fn collapse(s: &str) -> String {
    trim(&re!(r"\s+").replace_all(s, " ")).to_string()
}

pub fn decode_entities(s: &str) -> String {
    html_escape::decode_html_entities(s).into_owned()
}

/// `mb_convert_case($s, MB_CASE_TITLE)`: a letter opens a word unless the previous
/// cased run is still going; apostrophes and combining marks do not close it.
pub fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_word = false;
    for c in s.chars() {
        let cased = c.is_lowercase() || c.is_uppercase();
        if cased {
            if in_word {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            in_word = true;
        } else {
            out.push(c);
            let ignorable = matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '.' | ':' | '\u{b7}' | '\u{ad}' | '^' | '`' | '\u{a8}' | '\u{af}' | '\u{b4}' | '\u{b8}')
                || ('\u{300}'..='\u{36f}').contains(&c);
            if !ignorable {
                in_word = false;
            }
        }
    }
    out
}

/// Accent and case folding used by unquoted search and by name matching; mirrors what
/// utf8mb4_unicode_ci treats as equal for the scripts a home library holds.
pub fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    for c in s.nfd() {
        if unicode_normalization::char::is_combining_mark(c) {
            continue;
        }
        for l in c.to_lowercase() {
            match l {
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ø' => out.push('o'),
                'ł' => out.push('l'),
                'đ' | 'ð' => out.push('d'),
                'þ' => out.push_str("th"),
                'ı' => out.push('i'),
                '\u{2019}' | '\u{2018}' => out.push('\''),
                _ => out.push(l),
            }
        }
    }
    out
}

/// How a title or a name stands in a list: "Volume 2" before "Volume 10", and in Danish æ, ø, å after z.
pub fn sort_key(s: &str, danish: bool) -> String {
    let s = if danish { ["æ", "ø", "å", "aa"].iter().zip(["{a", "{b", "{c", "{c"]).fold(s.to_lowercase(), |s, (a, b)| s.replace(a, b)) } else { s.into() };
    re!(r"\d+").replace_all(&fold(&s), |m: &regex::Captures| format!("{:0>9}", m[0].trim_start_matches('0'))).into_owned()
}

/// Names on separate lines, without the gaps a paste leaves.
pub fn lines(s: &str) -> String {
    let s: Vec<String> = s.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(collapse).collect();
    trim(&re!(r"\n{3,}").replace_all(&s.join("\n"), "\n\n")).to_string()
}

/// App\Support\DescriptionText::toPlain
pub fn html_to_plain(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let t = re!(r"(?i)<(?:/?(?:p|div|li|ul|ol|h[1-6]|blockquote|tr|th|td)\b[^>]*|br\b[^>]*/?)>").replace_all(html, "\n");
    let t = strip_tags(&t);
    let t = decode_entities(&t).replace('\u{a0}', " ").replace('\r', "");
    let t = re!(r"[ \t]+").replace_all(&t, " ");
    let t = re!(r"\n{3,}").replace_all(&t, "\n\n");
    trim(&t).to_string()
}

/// A tag starts with a letter, `/`, `!` or `?`: "2 <3 e 5> 4" has none.
pub fn strip_tags(s: &str) -> String {
    let s = re!(r"(?s)<!--.*?-->").replace_all(s, "");
    re!(r#"(?s)<[A-Za-z/!?](?:[^>"']|"[^"]*"|'[^']*')*>"#).replace_all(&s, "").into_owned()
}

/// ScrapeController::normalizeText
pub fn normalize_scraped(s: &str) -> String {
    let s: String = s.chars().filter(|c| !('\u{80}'..='\u{9f}').contains(c)).collect();
    collapse(&s)
}

/// App\Support\EditionStatement::clean
pub fn clean_edition(raw: &str) -> String {
    let mut t = collapse(raw);
    t = trim(&re!(r"[\s/:;=,]+$").replace(&t, "")).to_string();
    if t.ends_with("].") {
        t.pop();
    }
    if let Some(m) = re!(r"^\[([^\[\]]*)\]$").captures(&t) {
        t = trim(&m[1]).to_string();
    }
    t
}

/// App\Support\PublicationPlace::clean
pub fn clean_place(raw: &str) -> String {
    let mut p = collapse(raw);
    let cut = |p: &str, r: &Regex| trim(&r.replace(p, "")).to_string();
    p = cut(&p, re!(r"[\s:;,/=]+$"));
    p = cut(&p, re!(r"(?i)\s*\[(u\.\s*a\.?|etc\.?|et al\.?|usw\.?|m\.\s*fl\.?|o\.\s*a\.?|ecc\.?|e altri|a\.\s*o\.?)\]$"));
    // (?<=\S)\s+\[[^\]]*$ : a group left open by a truncated source
    if let Some(m) = re!(r"^(.*?\S)\s+\[[^\]]*$").captures(&p) {
        p = trim(&m[1]).to_string();
    }
    if let Some(m) = re!(r"^\[([^\[\]]*)\]$").captures(&p) {
        p = trim(&m[1]).to_string();
    } else if p.matches('[').count() != p.matches(']').count() {
        p = trim(&p.replace(['[', ']'], "")).to_string();
    }
    p = cut(&p, re!(r"[\s:;,?]+$"));
    static UNKNOWN: OnceLock<Regex> = OnceLock::new();
    let unknown = UNKNOWN.get_or_init(|| {
        Regex::new(r"(?i)^(s\.?\s*l\.?|sine\s+loco|place\s+of\s+publication\s+not\s+identified|luogo\s+(di\s+pubblicazione\s+)?non\s+identificato|lieu\s+de\s+publication\s+non\s+identifi[ée]|o\.\s*O\.?|ohne\s+Ort)$").unwrap()
    });
    if p.is_empty() || unknown.is_match(&p) {
        return String::new();
    }
    p
}

pub fn places(list: &[String]) -> String {
    let mut out: Vec<String> = vec![];
    for p in list {
        let p = clean_place(p);
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out.join(", ")
}
