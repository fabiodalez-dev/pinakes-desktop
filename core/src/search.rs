//! Port of App\Support\ExactSearch: quoted terms match the exact spelling (accents
//! included, case ignored); plain terms ignore accents.

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Term {
    pub term: String,
    pub exact: bool,
}

const QUOTES: &str = "\"“”„«»";
pub const MAX_TERMS: usize = 20;

pub fn tokenize(q: &str) -> Vec<Term> {
    let (mut terms, mut word, mut phrase) = (vec![], String::new(), String::new());
    let (mut open, mut after_digit) = (false, false);
    let push = |terms: &mut Vec<Term>, s: &mut String, exact: bool| {
        let t = if exact { crate::text::collapse(s) } else { s.clone() };
        if !t.is_empty() {
            terms.push(Term { term: t, exact });
        }
        s.clear();
    };
    for c in q.chars() {
        if QUOTES.contains(c) {
            if open {
                push(&mut terms, &mut phrase, true);
                open = false;
            } else if (c == '"' || c == '”') && after_digit {
                word.push('"'); // 7" is an inch mark
            } else {
                push(&mut terms, &mut word, false);
                open = true;
            }
            after_digit = false;
            continue;
        }
        if open {
            phrase.push(c);
        } else if c.is_whitespace() {
            push(&mut terms, &mut word, false);
        } else {
            word.push(c);
        }
        after_digit = c.is_numeric() && crate::re!(r"^\d$").is_match(&c.to_string());
    }
    if open {
        push(&mut terms, &mut phrase, true);
    } else {
        push(&mut terms, &mut word, false);
    }
    terms
}

fn has_quote(v: &str) -> bool {
    let (mut open, mut prev_digit) = (false, false);
    for c in v.chars() {
        if QUOTES.contains(c) {
            if !open && (c == '"' || c == '”') && prev_digit {
                prev_digit = false;
                continue;
            }
            return true;
        }
        open = false;
        prev_digit = crate::re!(r"^\d$").is_match(&c.to_string());
    }
    false
}

pub fn parse_filter(v: &str) -> Term {
    let v = crate::text::trim(v);
    let toks = tokenize(v);
    let q = has_quote(v);
    if toks.is_empty() {
        return Term { term: if q { String::new() } else { v.into() }, exact: q };
    }
    if !q {
        return Term { term: v.into(), exact: false };
    }
    let exact = toks.iter().all(|t| t.exact);
    let words = toks.into_iter().map(|t| t.term).collect::<Vec<_>>().join(" ");
    Term { term: crate::text::collapse(&words), exact }
}

pub fn quoted_value(v: &str) -> Option<String> {
    let t = parse_filter(v);
    (t.exact && !t.term.is_empty()).then_some(t.term)
}

/// Every term must appear in the haystack.
pub fn matches(haystack: &str, folded: &str, terms: &[Term]) -> bool {
    let lower = haystack.to_lowercase();
    terms.iter().take(MAX_TERMS).all(|t| {
        if t.exact { lower.contains(&t.term.to_lowercase()) } else { folded.contains(&crate::text::fold(&t.term)) }
    })
}
