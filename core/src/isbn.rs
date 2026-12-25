//! Port of App\Support\IsbnFormatter and of the EAN rules of the CSV importer.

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

/// The codes in a text pasted from anywhere: as it was written, and the code when it is a good one.
/// What only looks like a code is told too: a digit mistyped is worth knowing. Numbers that are plainly
/// something else (a year, a price, a telephone) are left out.
pub fn in_text(text: &str, most: usize) -> Vec<(String, Option<String>)> {
    let mut out = vec![];
    // on one line: digits in groups, with a space, a dash or a dot between one group and the next
    for run in re!(r"\d(?:[\p{Pd}\x{AD}\x{A0}\x{2009}\x{202F} .]{0,3}\d)*(?:[\p{Pd}\x{AD}\x{A0}\x{2009}\x{202F} .]{0,3}[xX]\b)?").find_iter(text) {
        let (s, said) = (run.as_str(), &text[..run.start()]);
        let named = re!(r"(?i)isbn(?:[\s-]*1[03])?[\s:.]*\z").is_match(&said[said.char_indices().rev().nth(19).map_or(0, |x| x.0)..]);
        let g: Vec<regex::Match> = re!(r"[\dxX]+").find_iter(s).collect();
        let mut i = 0;
        while i < g.len() {
            if out.len() >= most { return out; }
            // the groups from this one on that make a code: the longest first, or an ISBN-10 would be seen inside a longer number
            let (mut good, mut wrong, mut n) = (None, None, 0);
            for j in i..g.len() {
                n += g[j].len();
                if n > 14 { break; }
                let (piece, all) = (&s[g[i].start()..g[j].end()], g[i..=j].iter().map(|x| x.as_str()).collect::<String>().to_uppercase());
                // spaces also part two numbers that have nothing to do with each other
                let loose = piece.chars().any(char::is_whitespace);
                let whole = !loose || all.starts_with("978") || all.starts_with("979") || (j - i == 3 && g[j].len() == 1);
                if !whole { continue; }
                if let Some(c) = typed(&all).or_else(|| normalize_ean(&all)) { good = Some((j, piece, c)); }
                else if n >= 9 && (!loose || named || all.starts_with("97")) { wrong = Some((j, piece)); }
            }
            match (good, wrong) {
                (Some((j, p, c)), _) => { out.push((p.to_string(), Some(c))); i = j + 1; }
                (None, Some((j, p))) => { out.push((p.to_string(), None)); i = j + 1; }
                _ => i += 1,
            }
        }
    }
    out
}
