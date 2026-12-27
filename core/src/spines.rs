//! A photograph of a shelf: the words on the spines, and which books they are. The reading is done by the system of this
//! computer, where it can (macOS); elsewhere the words are typed or pasted. The picture is neither kept nor sent anywhere.
use crate::{catalog, text, Error, Res};
use rusqlite::Connection;
use serde_json::{json, Value};

const MOST: usize = 120;

/// Whether this computer reads words in a picture by itself.
pub fn reads() -> bool { eyes::ready() }

/// A piece of writing: where it is in the photograph, in points of it from the top left.
#[derive(Clone, Debug)]
struct Bit { words: String, x: (f64, f64), y: (f64, f64) }
/// Written across, as on a book that lies down; the others go up or down along the spine.
fn level(b: &Bit) -> bool { b.x.1 - b.x.0 >= b.y.1 - b.y.0 }
fn shared(a: (f64, f64), b: (f64, f64)) -> f64 { ((a.1.min(b.1) - a.0.max(b.0)) / (a.1 - a.0).min(b.1 - b.0).max(1.0)).max(0.0) }
fn both(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { (a.0.min(b.0), a.1.max(b.1)) }

/// The words on each spine, one line a book as far as the eye of the computer goes: shelf by shelf from the top, and from left to right.
pub fn read(bytes: &[u8]) -> Res<Vec<String>> {
    if !reads() { return Err(Error::new(422, "Su questo computer il testo delle foto non si può leggere: scrivi o incolla i titoli.")); }
    let g = crate::pictures::gray(bytes, 4000).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
    let (w, h) = (g.width() as f64, g.height() as f64);
    let (mut left, mut all) = (g.clone(), Vec::<Bit>::new());
    // The reader follows one direction at a time, that of most of the words: what is read is covered, and the rest is looked at again
    // and turned, for some spines are written upwards and some downwards.
    for turned in [0, 90, 270, 0] {
        let i = match turned { 90 => image::imageops::rotate90(&left), 270 => image::imageops::rotate270(&left), _ => left.clone() };
        for (words, sure, [l, t, r, b]) in eyes::see(&i)? {
            if sure < 0.4 || words.chars().filter(|c| c.is_alphanumeric()).count() < 2 { continue; }
            let (x, y) = match turned { 90 => ((t, b), (1.0 - r, 1.0 - l)), 270 => ((1.0 - b, 1.0 - t), (l, r)), _ => ((l, r), (t, b)) };
            let b = Bit { words, x: (x.0 * w, x.1 * w), y: (y.0 * h, y.1 * h) };
            cover(&mut left, &b);
            if !all.iter().any(|o| shared(o.x, b.x) > 0.5 && shared(o.y, b.y) > 0.5) { all.push(b); }
        }
    }
    Ok(lines(&g, all))
}
/// Fills a piece with the colour around it.
fn cover(g: &mut image::GrayImage, b: &Bit) {
    let at = |v: f64, most: u32| (v.max(0.0) as u32).min(most - 1);
    let (x0, x1, y0, y1) = (at(b.x.0 - 2.0, g.width()), at(b.x.1 + 2.0, g.width()), at(b.y.0 - 2.0, g.height()), at(b.y.1 + 2.0, g.height()));
    let ground = *g.get_pixel(x0, y0);
    for y in y0..=y1 { for x in x0..=x1 { g.put_pixel(x, y, ground); } }
}
/// Whether two pieces are on one spine: between them there is the colour of the book, and not the edge of another or of the shelf.
fn plain(g: &image::GrayImage, a: (f64, f64), b: (f64, f64)) -> bool {
    let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as usize).clamp(1, 4000);
    let mut v: Vec<u8> = (0..=n).map(|i| { let k = i as f64 / n as f64; g.get_pixel(((a.0 + (b.0 - a.0) * k) as u32).min(g.width() - 1), ((a.1 + (b.1 - a.1) * k) as u32).min(g.height() - 1)).0[0] }).collect();
    let ends = |v: &[u8]| { let mut v = v.to_vec(); v.sort_unstable(); v[v.len() / 2] };
    let some = (v.len() / 8).max(1);
    if ends(&v[..some]).abs_diff(ends(&v[v.len() - some..])) > 32 { return false; }
    v.sort_unstable();
    let middle = v[v.len() / 2];
    v.iter().filter(|x| x.abs_diff(middle) <= 32).count() * 5 >= v.len() * 4
}

fn lines(g: &image::GrayImage, mut all: Vec<Bit>) -> Vec<String> {
    let mid = |v: (f64, f64)| (v.0 + v.1) / 2.0;
    // on one spine: one after the other along the way it is written, or, across, one line under the other
    let next = |a: &Bit, b: &Bit| level(a) == level(b) && if level(a) {
        let (l, r) = if a.x.0 <= b.x.0 { (a, b) } else { (b, a) };
        let (up, low) = if a.y.0 <= b.y.0 { (a, b) } else { (b, a) };
        shared(a.y, b.y) > 0.6 && r.x.0 - l.x.1 < 0.25 * g.width() as f64 && plain(g, (l.x.1, mid(l.y)), (r.x.0, mid(l.y)))
            || shared(a.x, b.x) > 0.6 && low.y.0 - up.y.1 < 0.8 * (low.y.1 - low.y.0) && plain(g, (mid(low.x), up.y.1), (mid(low.x), low.y.0))
    } else {
        let (up, low) = if a.y.0 <= b.y.0 { (a, b) } else { (b, a) };
        shared(a.x, b.x) > 0.6 && plain(g, (mid(up.x), up.y.1), (mid(up.x), low.y.0))
    };
    type Group = ((f64, f64), Vec<Bit>);
    let split = |l: Vec<Bit>, side: fn(&Bit) -> (f64, f64), least: f64| { let mut out: Vec<Group> = vec![]; for b in l { match out.iter_mut().find(|o| shared(o.0, side(&b)) > least) { Some(o) => { o.0 = both(o.0, side(&b)); o.1.push(b); } None => out.push((side(&b), vec![b])) } } out };
    all.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
    let mut spines: Vec<Vec<Bit>> = vec![];
    for b in all {
        // a piece in the middle joins what is on its two sides
        let (with, others): (Vec<_>, Vec<_>) = spines.into_iter().partition(|s| s.iter().any(|o| next(o, &b)));
        spines = others;
        spines.push(with.into_iter().flatten().chain([b]).collect());
    }
    for s in &mut spines {
        s.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
        if level(&s[0]) { *s = split(std::mem::take(s), |b| b.y, 0.6).into_iter().flat_map(|mut l| { l.1.sort_by(|a, b| a.x.0.total_cmp(&b.x.0)); l.1 }).collect(); }
    }
    let mut books: Vec<Bit> = spines.into_iter().map(|s| Bit {
        words: text::collapse(&s.iter().map(|b| b.words.as_str()).collect::<Vec<_>>().join(" ")),
        x: s.iter().map(|b| b.x).reduce(both).unwrap_or_default(), y: s.iter().map(|b| b.y).reduce(both).unwrap_or_default(),
    }).collect();
    books.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
    // the shelves, and in each the columns: a book standing is one of its own, a pile is read from the top
    let mut out = vec![];
    for (_, mut row) in split(books, |b| b.y, 0.3) {
        row.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
        let mut columns = split(row, |b| b.x, 0.5);
        columns.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        out.extend(columns.into_iter().flat_map(|c| c.1).map(|b| b.words));
    }
    out.truncate(MOST);
    out
}

/// The words that say which book it is: not the small ones, which are in every title.
fn words(s: &str) -> Vec<String> {
    // two pieces read as one: "rosaBompiani"
    let s = re!(r"(\p{Ll}{3})(\p{Lu})").replace_all(s, "$1 $2");
    text::fold(&s).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 || w.chars().all(|c| c.is_ascii_digit()) && !w.is_empty()).map(String::from).collect()
}
/// The same word, or one with a letter read wrong.
fn alike(a: &str, b: &str) -> bool {
    if a == b { return true; }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().min(b.len()) < 5 || a.len().abs_diff(b.len()) > 1 { return false; }
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    a.len().max(b.len()) - head - tail <= 1
}

/// How sure it is that these words are on the spine of this book: the title, and who wrote it.
pub fn sure(seen: &str, title: &str, author: &str) -> &'static str {
    let seen = words(seen);
    let main = title.split([':', '/', '(']).next().unwrap_or("");
    let (t, a) = (words(main), words(author));
    let here = |w: &String| seen.iter().any(|s| alike(s, w));
    let part = if t.is_empty() { 0.0 } else { t.iter().filter(|w| here(w)).count() as f64 / t.len() as f64 };
    // a surname is enough: names are often left out, or shortened
    let who = a.iter().any(|w| w.chars().count() > 3 && here(w)) || a.last().is_some_and(here);
    match (part, who) {
        (p, true) if p >= 1.0 => "sicuro",
        (p, false) if p >= 1.0 && t.len() > 1 => "probabile",
        (p, true) if p >= 0.6 => "probabile",
        (p, w) if p >= 0.5 || w && p > 0.0 => "dubbio",
        _ => "",
    }
}
fn rank(s: &str) -> usize { ["sicuro", "probabile", "dubbio", ""].iter().position(|x| *x == s).unwrap_or(3) }

/// What is already in the library with these words on its spine.
fn mine(c: &Connection, seen: &str) -> Res<Value> {
    let l = catalog::rows(c, "SELECT l.id, l.titolo, l.is_desiderata, l.posizione_id, (SELECT group_concat(a.nome, ' ') FROM libri_autori la JOIN autori a ON a.id = la.autore_id WHERE la.libro_id = l.id AND la.ruolo = 'principale') AS autori FROM libri l WHERE l.deleted_at IS NULL", &[])?;
    Ok(l.into_iter().map(|b| (sure(seen, b["titolo"].as_str().unwrap_or(""), b["autori"].as_str().unwrap_or("")), b)).filter(|x| rank(x.0) < 2)
        .min_by_key(|x| (rank(x.0), std::cmp::Reverse(x.1["titolo"].as_str().map_or(0, str::len)))).map(|(s, mut b)| { b["certezza"] = json!(s); b }).unwrap_or(Value::Null))
}

/// One line: the book it is here, or those the catalogues have with these words, the surest first.
pub fn find(app: &crate::App, seen: &str, search: impl Fn(&str) -> Res<Value>) -> Res<Value> {
    let seen: String = text::collapse(seen).chars().take(200).collect();
    if words(&seen).is_empty() { return Err(Error::new(422, "Scrivi almeno tre lettere.")); }
    let here = mine(&app.db(), &seen)?;
    if here["certezza"] == "sicuro" { return Ok(json!({ "testo": seen, "mio": here, "items": [] })); }
    // the whole line first; then its longest words, for a publisher or a letter read wrong is enough to find nothing
    let mut long = words(&seen);
    long.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    long.truncate(3);
    let few = words(&seen).into_iter().filter(|w| long.contains(w)).collect::<Vec<_>>().join(" ");
    let (mut items, mut silent): (Vec<Value>, Option<Error>) = (vec![], None);
    for q in [seen.as_str(), few.as_str()] {
        match search(q) {
            Ok(v) => items.extend(v["items"].as_array().into_iter().flatten().cloned()),
            Err(e) => silent = Some(e),
        }
        if items.iter().any(|i| rank(sure(&seen, i["titolo"].as_str().unwrap_or(""), i["autore"].as_str().unwrap_or(""))) < 2) { break; }
    }
    for i in &mut items { i["certezza"] = json!(sure(&seen, i["titolo"].as_str().unwrap_or(""), i["autore"].as_str().unwrap_or(""))); }
    items.retain(|i| i["certezza"] != "");
    if let Some(e) = silent.filter(|_| items.is_empty() && here.is_null()) { return Err(e); }
    items.sort_by_key(|i| rank(i["certezza"].as_str().unwrap_or("")));
    let mut seen_codes = std::collections::HashSet::new();
    items.retain(|i| i["isbn"].as_str().is_none_or(|c| seen_codes.insert(c.to_string())));
    items.truncate(6);
    Ok(json!({ "testo": seen, "mio": here, "items": items }))
}

type Seen = (String, f64, [f64; 4]);

#[cfg(target_os = "macos")]
mod eyes {
    //! The reader of the system, Vision: it works on this computer, without the network.
    use super::Seen;
    use crate::{Error, Res};
    use objc2::{msg_send, rc::{autoreleasepool, Allocated, Retained}, runtime::{AnyClass, AnyObject}, sel};
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};

    #[link(name = "Vision", kind = "framework")]
    unsafe extern "C" {}
    #[repr(C)] #[derive(Clone, Copy)] struct Point { x: f64, y: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Rect { at: Point, size: Point }
    unsafe impl objc2::Encode for Point { const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl objc2::Encode for Rect { const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGRect", &[Point::ENCODING, objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING])]); }

    pub fn ready() -> bool { AnyClass::get(c"VNRecognizeTextRequest").is_some() }

    pub fn see(i: &image::GrayImage) -> Res<Vec<Seen>> {
        let broken = |why: &str| Error::new(500, "La lettura della foto non è riuscita: scrivi o incolla i titoli.").with(serde_json::json!(why));
        let mut png = std::io::Cursor::new(vec![]);
        i.write_to(&mut png, image::ImageFormat::Png).map_err(|e| broken(&e.to_string()))?;
        let (Some(asks), Some(reader)) = (AnyClass::get(c"VNRecognizeTextRequest"), AnyClass::get(c"VNImageRequestHandler")) else { return Err(broken("Vision")) };
        // SAFETY: every message is one of those the two classes document since macOS 10.15, with the types written there; what is
        // newer is asked for before it is used. All that is made here is released with the pool.
        autoreleasepool(|_| unsafe {
            let ask: Retained<AnyObject> = msg_send![asks, new];
            let _: () = msg_send![&*ask, setRecognitionLevel: 0isize]; // accurate
            let _: () = msg_send![&*ask, setUsesLanguageCorrection: true];
            let _: () = msg_send![&*ask, setMinimumTextHeight: 0.008f32];
            let new: bool = msg_send![&*ask, respondsToSelector: sel!(supportedRecognitionLanguagesAndReturnError:)];
            if new {
                let known: Option<Retained<NSArray<NSString>>> = msg_send![&*ask, supportedRecognitionLanguagesAndReturnError: std::ptr::null_mut::<*mut NSError>()];
                let known: Vec<String> = known.map(|k| k.iter().map(|s| s.to_string()).collect()).unwrap_or_default();
                let want: Vec<Retained<NSString>> = ["it-IT", "en-US", "fr-FR", "de-DE", "es-ES", "da-DK", "ar-SA", "zh-Hans"].iter().filter(|l| known.iter().any(|k| k == *l)).map(|l| NSString::from_str(l)).collect();
                if !want.is_empty() { let l = NSArray::from_retained_slice(&want); let _: () = msg_send![&*ask, setRecognitionLanguages: &*l]; }
            }
            let data = NSData::with_bytes(png.get_ref());
            let none: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
            let made: Allocated<AnyObject> = msg_send![reader, alloc];
            let hand: Retained<AnyObject> = msg_send![made, initWithData: &*data, options: &*none];
            let list = NSArray::from_slice(&[&*ask]);
            let mut why: *mut NSError = std::ptr::null_mut();
            let done: bool = msg_send![&*hand, performRequests: &*list, error: &mut why];
            if !done { return Err(broken(&why.as_ref().map(|e| e.localizedDescription().to_string()).unwrap_or_default())); }
            let found: Option<Retained<NSArray<AnyObject>>> = msg_send![&*ask, results];
            let mut out = vec![];
            for o in found.iter().flat_map(|f| f.iter()) {
                let top: Retained<NSArray<AnyObject>> = msg_send![&*o, topCandidates: 1usize];
                let Some(t) = top.firstObject() else { continue };
                let s: Retained<NSString> = msg_send![&*t, string];
                let sure: f32 = msg_send![&*t, confidence];
                let b: Rect = msg_send![&*o, boundingBox];
                // Vision counts from the bottom
                out.push((s.to_string(), sure as f64, [b.at.x, 1.0 - b.at.y - b.size.y, b.at.x + b.size.x, 1.0 - b.at.y]));
            }
            Ok(out)
        })
    }
}
#[cfg(not(target_os = "macos"))]
mod eyes {
    pub fn ready() -> bool { false }
    pub fn see(_: &image::GrayImage) -> crate::Res<Vec<super::Seen>> { Ok(vec![]) }
}
