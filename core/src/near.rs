//! What is written almost like the words somebody looked for: for when there is little or nothing written just like them.
use crate::{catalog, isbn, search, text, Req, Res};
use rusqlite::{params_from_iter, Connection};
use serde_json::{json, Value};
use std::collections::HashMap;

/// With more results than this nobody has made a mistake.
const FEW: i64 = 5;
const MOST: usize = 12;
/// A word longer than this is not one: the time a search takes has a limit whatever is pasted in it.
const LONGEST: usize = 40;

/// How many letters may be wrong. A number is right or wrong: the volume after is another volume.
fn slips(w: &[char]) -> usize { if w.iter().any(|c| c.is_numeric()) { return 0; } match w.len() { 0..=1 => 0, 2..=6 => 1, _ => 2 } }
/// A word with too few letters to look for anything by itself; and only another small word is near it.
const SMALL: usize = 3;

/// The letters to change, add, take away or swap to go from `a` to `b`, or to the beginning of `b`: one may still be writing.
/// None when they are more than `most`.
fn distance(a: &[char], b: &[char], most: usize) -> Option<usize> {
    if a.len() > b.len() + most { return None; }
    // what is past this point is too far whatever it is
    let b = &b[..b.len().min(a.len() + most)];
    let (mut before, mut last): (Vec<usize>, Vec<usize>) = (vec![], (0..=b.len()).collect());
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let same = a[i - 1] == b[j - 1];
            row[j] = (last[j - 1] + usize::from(!same)).min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { row[j] = row[j].min(before[j - 2] + 1); }
        }
        if row.iter().min().is_some_and(|m| *m > most) { return None; }
        before = std::mem::replace(&mut last, row);
    }
    last.into_iter().min().filter(|d| *d <= most)
}

/// One of the words looked for. Every word of the library is measured once, however many titles have it.
struct Word { letters: Vec<char>, plain: String, known: HashMap<String, Option<usize>> }
impl Word {
    fn new(s: &str) -> Self { Word { letters: s.chars().collect(), plain: s.into(), known: HashMap::new() } }
    fn cost(&mut self, folded: &str) -> Option<usize> {
        if folded.contains(&self.plain) { return Some(0); }
        let (most, small) = (slips(&self.letters), self.letters.len() <= SMALL);
        if most == 0 { return None; }
        words(folded).filter(|w| !small || w.chars().count() <= SMALL).filter_map(|w| {
            if let Some(d) = self.known.get(w) { return *d; }
            let d = distance(&self.letters, &w.chars().take(LONGEST).collect::<Vec<_>>(), most);
            self.known.insert(w.into(), d);
            d
        }).min()
    }
}
fn words(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) }
fn total(q: &mut [Word], folded: &str) -> Option<usize> { q.iter_mut().map(|w| w.cost(folded)).sum() }

/// The titles and the authors nearest to what was looked for, among what the other filters leave; never those found already.
pub fn near(c: &Connection, r: &Req) -> Res<Value> {
    let none = || Ok(json!({ "items": [], "autori": [] }));
    let terms = search::terms(r.q("q"));
    // quotes ask for just that, and a code is right or wrong
    if terms.is_empty() || terms.iter().any(|t| t.exact || isbn::typed(&t.term).is_some()) { return none(); }
    let folded: Vec<String> = terms.iter().map(|t| text::fold(&t.term)).collect();
    let mut q: Vec<Word> = folded.iter().flat_map(|t| words(t)).filter(|w| w.chars().count() <= LONGEST).map(Word::new).collect();
    if !q.iter().any(|w| w.letters.len() > SMALL) { return none(); }
    let (w, p) = catalog::filter(c, r)?;
    // one reading says whether the found ones are few and which they are, and stops at the first too many
    let found: Vec<i64> = c.prepare(&format!("SELECT l.id FROM libri l {w} LIMIT {}", FEW + 1))?.query_map(params_from_iter(&p), |x| x.get(0))?.collect::<Result<_, _>>()?;
    if found.len() as i64 > FEW { return none(); }

    let mut open = Req::new("GET", &r.path, vec![]);
    open.query = r.query.clone();
    open.query.remove("q");
    let (w, p) = catalog::filter(c, &open)?;
    let mut by: HashMap<i64, Vec<usize>> = HashMap::new();
    // of each author: the number, the name folded, how many items
    let mut who: Vec<(i64, String, i64)> = vec![];
    let mut at: HashMap<i64, usize> = HashMap::new();
    let mut st = c.prepare(&format!("SELECT x.libro_id, a.id, a.nome || ' ' || coalesce(a.pseudonimo, '') FROM libri_autori x JOIN autori a ON a.id = x.autore_id JOIN libri l ON l.id = x.libro_id {w}"))?;
    let mut rows = st.query(params_from_iter(&p))?;
    while let Some(x) = rows.next()? {
        let (book, id) = (x.get(0)?, x.get::<_, i64>(1)?);
        let k = match at.get(&id) { Some(k) => *k, None => { who.push((id, text::fold(x.get_ref(2)?.as_str().unwrap_or("")), 0)); at.insert(id, who.len() - 1); who.len() - 1 } };
        let l = by.entry(book).or_default();
        if !l.contains(&k) { l.push(k); who[k].2 += 1; }
    }
    let mut best: Vec<(usize, String, i64)> = vec![];
    let mut st = c.prepare(&format!("SELECT l.id, l.titolo || ' ' || coalesce(l.sottotitolo, '') FROM libri l {w}"))?;
    let mut rows = st.query(params_from_iter(&p))?;
    while let Some(x) = rows.next()? {
        let id: i64 = x.get(0)?;
        if found.contains(&id) { continue; }
        let mut s = text::fold(x.get_ref(1)?.as_str().unwrap_or(""));
        for k in by.get(&id).into_iter().flatten() { s.push(' '); s.push_str(&who[*k].1); }
        if let Some(d) = total(&mut q, &s) { best.push((d, s, id)); }
    }
    best.sort();
    best.truncate(MOST);
    let items = best.into_iter().map(|(_, _, id)| catalog::get_any(c, id)).collect::<Res<Vec<_>>>()?;

    let mut people: Vec<(usize, i64, i64)> = who.iter().filter_map(|(id, s, n)| total(&mut q, s).filter(|d| *d > 0).map(|d| (d, -n, *id))).collect();
    people.sort();
    let authors = people.into_iter().take(5).map(|(_, n, id)| Ok(json!({ "id": id, "nome": c.query_row("SELECT coalesce(nullif(pseudonimo, ''), nome) FROM autori WHERE id = ?", [id], |x| x.get::<_, String>(0))?, "n": -n }))).collect::<Res<Vec<_>>>()?;
    Ok(json!({ "items": items, "autori": authors }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_wrong_are_counted_as_a_person_would() {
        let d = |a: &str, b: &str, n| distance(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), n);
        for (a, b, n) in [("rossa", "rosa", 1), ("rosa", "rosa", 0), ("calvnio", "calvino", 1), ("dostoevsky", "dostoevskij", 1), ("marq", "marquez", 0), ("orwel", "orwell", 0), ("murakmi", "murakami", 1)] { assert_eq!(d(a, b, 2), Some(n), "{a} {b}"); }
        assert_eq!(d("calvino", "camilleri", 2), None);
        assert_eq!(d("libro", "", 1), None);
    }
}
