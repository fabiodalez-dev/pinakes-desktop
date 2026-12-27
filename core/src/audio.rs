//! What a recording says of itself: title, who reads, how long it lasts, its chapters.
//! Only the parts that speak are read, never the sound: a file of a gigabyte costs what a small one does.
use crate::{ebook::{who, year, Info}, text, Error, Res};
use serde_json::{json, Map, Value};
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::Path};

/// All that is said in a file, cover included.
const WORDS: u64 = 48 << 20;
const CHAPTERS: usize = 5000;
/// The tracks of a recording that are looked at, and the chapters they may name.
const TRACKS: usize = 1000;
const NAMED: usize = 64;

fn odd() -> Error { Error::new(422, "Il file è illeggibile o danneggiato.") }
fn be(b: &[u8], i: usize, n: usize) -> u64 { b.get(i..i.saturating_add(n)).map_or(0, |b| b.iter().fold(0, |a, x| a << 8 | *x as u64)) }
fn le(b: &[u8], i: usize, n: usize) -> u64 { b.get(i..i.saturating_add(n)).map_or(0, |b| b.iter().rev().fold(0, |a, x| a << 8 | *x as u64)) }
fn piece(f: &mut File, at: u64, n: u64) -> Res<Vec<u8>> {
    if n > WORDS { return Err(odd()); }
    f.seek(SeekFrom::Start(at))?;
    let mut b = vec![];
    f.take(n).read_to_end(&mut b)?;
    Ok(b)
}

/// What the tags of any format come to. The names are those of the comments of Ogg; the others are brought to them.
#[derive(Default)]
struct Said { tags: Vec<(String, String)>, cover: Option<Vec<u8>>, secs: f64, chapters: Vec<(f64, String)>, locked: bool }
impl Said {
    fn put(&mut self, k: &str, v: &str) { let v = text::collapse(v.trim_matches('\0')); if !v.is_empty() && self.tags.len() < 2000 { self.tags.push((k.to_uppercase(), v)); } }
    fn get(&self, keys: &[&str]) -> Option<&str> { keys.iter().find_map(|k| self.tags.iter().find(|t| t.0 == *k)).map(|t| t.1.as_str()) }
}

pub fn info(path: &Path, kind: &str) -> Res<Info> {
    let s = said(path, kind)?;
    let mut m = Map::new();
    // in a book in more files the title of each is that of a chapter
    if let Some(t) = s.get(&["ALBUM", "TITLE"]) { m.insert("titolo".into(), json!(t)); }
    let many = |k: &[&str], r: &'static str| s.get(k).map(|v| v.split([';', '/', '&']).map(|n| (n.trim().to_string(), r)).collect::<Vec<_>>()).unwrap_or_default();
    m.insert("autori".into(), who(many(&["ALBUMARTIST", "ARTIST", "AUTHOR"], "principale")));
    // who makes audiobooks writes who reads them where the composer goes
    for (k, keys) in [("interpreti", &["NARRATOR", "NARRATEDBY", "PERFORMER", "COMPOSER"][..]), ("descrizione", &["DESCRIPTION", "COMMENT"])] { if let Some(v) = s.get(keys) { m.insert(k.into(), json!(text::html_to_plain(v).chars().take(20_000).collect::<String>())); } }
    if let Some(p) = s.get(&["PUBLISHER", "ORGANIZATION", "LABEL"]) { m.insert("editori".into(), json!([{ "nome": p }])); }
    if let Some(y) = s.get(&["DATE", "YEAR"]) { m.insert("anno_pubblicazione".into(), year(y)); }
    if let Some(l) = s.get(&["LANGUAGE"]){ m.insert("lingua".into(), json!(crate::lang::normalize(l))); }
    if let Some(i) = s.get(&["ISBN"]) { crate::ebook::code(&mut m, i); }
    crate::metadata::add(&mut m,"formato_audio",&kind.to_uppercase());
    if !s.chapters.is_empty(){crate::metadata::add(&mut m,"capitoli",&s.chapters.len().to_string());}
    let secs = Some(s.secs).filter(|n| n.is_finite() && (1.0..1e7).contains(n)).map(|n| n.round() as i64);
    if let Some(n) = secs { m.insert("durata_minuti".into(), json!(((n + 30) / 60).max(1))); }
    Ok(Info { item: m, cover: s.cover, locked: s.locked, secs })
}
/// Where each chapter begins, in seconds. Empty when the file does not say.
pub fn chapters(path: &Path, kind: &str) -> Res<Vec<Value>> {
    let mut v = said(path, kind)?.chapters;
    v.retain(|c| c.0.is_finite() && c.0 >= 0.0);
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(v.into_iter().map(|(at, t)| json!({ "da": (at * 1000.0).round() / 1000.0, "titolo": t })).collect())
}
fn said(path: &Path, kind: &str) -> Res<Said> {
    let mut f = File::open(path)?;
    let n = f.metadata()?.len();
    let mut s = Said::default();
    match kind { "mp3" | "aac" => mp3(&mut f, n, kind, &mut s)?, "m4b" | "m4a" => mp4(&mut f, n, &mut s)?, "ogg" => ogg(&mut f, n, &mut s)?, "flac" => flac(&mut f, &mut s)?, "wav" => wav(&mut f, n, &mut s)?, _ => {} }
    s.chapters.truncate(CHAPTERS);
    Ok(s)
}

// ---- MP3 -----------------------------------------------------------------------

/// The words of a frame: the first byte says how they are written.
fn plain(b: &[u8]) -> String {
    let (Some(k), b) = (b.first(), b.get(1..).unwrap_or(&[])) else { return String::new() };
    match k {
        1 | 2 => { let big = *k == 2 || b.starts_with(&[0xfe, 0xff]); let b = if b.starts_with(&[0xfe, 0xff]) || b.starts_with(&[0xff, 0xfe]) { &b[2..] } else { b }; let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|&c| if big { u16::from_be_bytes(c) } else { u16::from_le_bytes(c) }).collect(); String::from_utf16_lossy(&u) }
        3 => String::from_utf8_lossy(b).into_owned(),
        _ => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned(),
    }
}
/// A first part closed by a zero, and what comes after it.
fn halves(b: &[u8]) -> (&[u8], &[u8]) {
    let (k, b) = (b.first().copied().unwrap_or(0), b.get(1..).unwrap_or(&[]));
    if k == 1 || k == 2 { let i = b.as_chunks::<2>().0.iter().position(|&c| c == [0, 0]).map_or(b.len(), |i| i * 2); (&b[..i], b.get(i + 2..).unwrap_or(&[])) } else { let i = b.iter().position(|x| *x == 0).unwrap_or(b.len()); (&b[..i], b.get(i + 1..).unwrap_or(&[])) }
}
fn with(k: u8, b: &[u8]) -> String { plain(&[&[k], b].concat()) }
fn id3(b: &[u8], v: u8, s: &mut Said, deep: bool) {
    let (name, head) = if v == 2 { (3, 6) } else { (4, 10) };
    let mut i = 0;
    while let Some(k) = b.get(i..i + name).filter(|k| k[0] != 0) {
        let n = match v { 2 => be(b, i + 3, 3), 3 => be(b, i + 4, 4), _ => (0..4).fold(0, |a, j| a << 7 | be(b, i + 4 + j, 1) & 0x7f) } as usize;
        let Some(d) = b.get(i + head..).and_then(|x| x.get(..n)).filter(|d| !d.is_empty()) else { break };
        i += head + n;
        let key = match k {
            b"TIT2" | b"TT2" => "TITLE", b"TALB" | b"TAL" => "ALBUM", b"TPE1" | b"TP1" => "ARTIST", b"TPE2" | b"TP2" => "ALBUMARTIST", b"TCOM" | b"TCM" => "COMPOSER", b"TPUB" | b"TPB" => "PUBLISHER",
            b"TDRC" | b"TYER" | b"TYE" | b"TDRL" => "DATE", b"TLAN" | b"TLA" => "LANGUAGE", _ => "",
        };
        if !key.is_empty() { s.put(key, &plain(d).split('\0').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ")); continue; }
        match k {
            b"TXXX" | b"TXX" => { let (a, z) = halves(d); s.put(&with(d[0], a), &with(d[0], z)); }
            b"COMM" | b"COM" if n > 4 => { let r = [&d[..1], &d[4..]].concat(); let (a, z) = halves(&r); if with(d[0], a).is_empty() { s.put("COMMENT", &with(d[0], z)); } }
            b"TLEN" => s.secs = plain(d).trim_matches('\0').trim().parse::<f64>().unwrap_or(0.0) / 1000.0,
            b"APIC" if s.cover.is_none() => if let Some(m) = d[1..].iter().position(|x| *x == 0) { if let Some(r) = d.get(m + 3..) { s.cover = Some(halves(&[&d[..1], r].concat()).1.to_vec()); } },
            b"PIC" if s.cover.is_none() && n > 5 => s.cover = Some(halves(&[&d[..1], &d[5..]].concat()).1.to_vec()),
            b"CHAP" if deep && s.chapters.len() < CHAPTERS => if let Some(z) = d.iter().position(|x| *x == 0) {
                let mut own = Said::default();
                id3(d.get(z + 17..).unwrap_or(&[]), v, &mut own, false);
                s.chapters.push((be(d, z + 1, 4) as f64 / 1000.0, own.get(&["TITLE"]).unwrap_or("").into()));
            },
            _ => {}
        }
    }
}
fn mp3(f: &mut File, all: u64, kind: &str, s: &mut Said) -> Res<()> {
    let h = piece(f, 0, 10)?;
    let mut at = 0;
    if h.starts_with(b"ID3") && h.len() == 10 {
        let n = (0..4).fold(0, |a, j| a << 7 | be(&h, 6 + j, 1) & 0x7f);
        at = 10 + n + if h[5] & 0x10 != 0 { 10 } else { 0 };
        let mut b = piece(f, 10, n)?;
        // zeros put in so that nobody would take the words for sound
        if h[5] & 0x80 != 0 && h[3] < 4 { let mut was = 0; b.retain(|x| { let keep = !(was == 0xff && *x == 0); was = *x; keep }); }
        let skip = if h[5] & 0x40 == 0 || h[3] == 2 { 0 } else if h[3] == 3 { be(&b, 0, 4) as usize + 4 } else { (0..4).fold(0, |a, j| a << 7 | be(&b, j, 1) & 0x7f) as usize };
        id3(b.get(skip..).unwrap_or(&[]), h[3], s, true);
    }
    if kind == "aac" { return Ok(()); }
    // the first bit of sound says how fast the bytes go, and often how many there are
    let b = piece(f, at, 64 << 10)?;
    const RATES: [[u64; 15]; 2] = [[0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320], [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]];
    for i in 0..b.len().saturating_sub(4) {
        // the third layer only: it is what an MP3 is
        if b[i] != 0xff || b[i + 1] & 0xe6 != 0xe2 || b[i + 2] >> 4 == 15 || b[i + 2] >> 4 == 0 || b[i + 2] >> 2 & 3 == 3 { continue; }
        let (one, slow) = (b[i + 1] >> 3 & 3 == 3, match b[i + 1] >> 3 & 3 { 3 => 1, 2 => 2, 0 => 4, _ => continue });
        let (rate, hz) = (RATES[!one as usize][(b[i + 2] >> 4) as usize], [44_100, 48_000, 32_000][(b[i + 2] >> 2 & 3) as usize] / slow);
        let (each, mono) = (if one { 1152 } else { 576 }, b[i + 3] >> 6 == 3);
        let x = i + 4 + match (one, mono) { (true, false) => 32, (false, true) => 9, _ => 17 };
        let frames = match b.get(x..x + 4) { Some(b"Xing" | b"Info") if be(&b, x + 4, 4) & 1 == 1 => be(&b, x + 8, 4), _ if b.get(i + 36..i + 40) == Some(b"VBRI") => be(&b, i + 50, 4), _ => 0 };
        s.secs = if frames > 0 { (frames * each) as f64 / hz as f64 } else if s.secs > 0.0 { s.secs } else { all.saturating_sub(at + i as u64) as f64 * 8.0 / (rate * 1000) as f64 };
        break;
    }
    Ok(())
}

// ---- MP4 -----------------------------------------------------------------------

/// The boxes inside a box: name, what each holds.
fn boxes(b: &[u8]) -> Vec<(&[u8], &[u8])> {
    let (mut v, mut i) = (vec![], 0);
    while v.len() < 10_000 {
        let Some(k) = b.get(i + 4..i + 8) else { break };
        let (h, n) = match be(b, i, 4) as usize { 1 => (16, be(b, i + 8, 8) as usize), 0 => (8, b.len() - i), n => (8, n) };
        let Some(d) = i.checked_add(n).filter(|_| n >= h).and_then(|to| b.get(i + h..to)) else { break };
        v.push((k, d));
        i += n;
    }
    v
}
fn inside<'a>(b: &'a [u8], way: &[&[u8]]) -> Option<&'a [u8]> { way.iter().try_fold(b, |b, k| boxes(b).into_iter().find(|x| x.0 == *k).map(|x| x.1)) }
/// How many units in a second, and how many in all.
fn time(b: &[u8]) -> (f64, f64) { if b.first() == Some(&1) { (be(b, 20, 4) as f64, be(b, 24, 8) as f64) } else { (be(b, 12, 4) as f64, be(b, 16, 4) as f64) } }
fn mp4(f: &mut File, all: u64, s: &mut Said) -> Res<()> {
    let (mut at, mut moov) = (0u64, vec![]);
    for _ in 0..10_000 {
        let h = piece(f, at, 16)?;
        if h.len() < 8 { break; }
        let n = match be(&h, 0, 4) { 1 => be(&h, 8, 8), 0 => all - at, n => n };
        if &h[4..8] == b"ftyp" && piece(f, at + 8, 4)?.starts_with(b"aax") { s.locked = true; }
        if &h[4..8] == b"moov" { let own = if be(&h, 0, 4) == 1 { 16 } else { 8 }; moov = piece(f, at + own, n.saturating_sub(own))?; break; }
        at = match at.checked_add(n) { Some(x) if n >= 8 && x < all => x, _ => break };
    }
    if let Some(b) = inside(&moov, &[b"mvhd"]) { let (u, n) = time(b); if u > 0.0 { s.secs = n / u; } }
    if let Some(l) = inside(&moov, &[b"udta", b"meta"]).and_then(|m| m.get(4..)).and_then(|m| inside(m, &[b"ilst"])) {
        for (k, d) in boxes(l) {
            let own = boxes(d);
            let Some(v) = own.iter().find(|x| x.0 == b"data").and_then(|x| x.1.get(8..)) else { continue };
            let named = own.iter().find(|x| x.0 == b"name").and_then(|x| x.1.get(4..)).map(|n| String::from_utf8_lossy(n).into_owned());
            let key = match k { b"\xa9nam" => "TITLE", b"\xa9alb" => "ALBUM", b"\xa9ART" => "ARTIST", b"aART" => "ALBUMARTIST", b"\xa9wrt" => "COMPOSER", b"\xa9nrt" => "NARRATOR", b"\xa9day" => "DATE", b"\xa9pub" => "PUBLISHER", b"ldes" | b"desc" => "DESCRIPTION", b"\xa9cmt" => "COMMENT", b"----" => named.as_deref().unwrap_or(""), _ => "" };
            if k == b"covr" { s.cover.get_or_insert_with(|| v.to_vec()); } else if !key.is_empty() { s.put(key, &String::from_utf8_lossy(v)); }
        }
    }
    // the chapters are a track of words, or a list of their own
    let tracks: Vec<&[u8]> = boxes(&moov).into_iter().filter(|x| x.0 == b"trak").map(|x| x.1).collect();
    if tracks.iter().any(|t| inside(t, &[b"mdia", b"minf", b"stbl", b"stsd"]).is_some_and(|b| [&b"drms"[..], b"aavd"].contains(&b.get(12..16).unwrap_or(&[])))) { s.locked = true; }
    if let Some(t) = words(&tracks) { s.chapters = track(f, t).unwrap_or_default(); }
    if s.chapters.is_empty() { if let Some(b) = inside(&moov, &[b"udta", b"chpl"]) { s.chapters = list(b); } }
    Ok(())
}
/// The track of words another one names as its chapters.
fn words<'a>(tracks: &[&'a [u8]]) -> Option<&'a [u8]> {
    let number = |t: &[u8]| inside(t, &[b"tkhd"]).map(|b| if b.first() == Some(&1) { be(b, 20, 4) } else { be(b, 12, 4) });
    // each track is looked at once, and few are asked for: a file may name millions
    let tracks = &tracks[..tracks.len().min(TRACKS)];
    let mut told = std::collections::HashMap::new();
    for t in tracks.iter().filter(|t| inside(t, &[b"mdia", b"hdlr"]).and_then(|b| b.get(8..12)) == Some(b"text")) { if let Some(n) = number(t) { told.entry(n).or_insert(*t); } }
    tracks.iter().filter_map(|t| inside(t, &[b"tref", b"chap"])).flat_map(|b| b.as_chunks::<4>().0.iter().map(|c| be(c, 0, 4))).take(NAMED).find_map(|n| told.get(&n).copied())
}
fn list(b: &[u8]) -> Vec<(f64, String)> {
    let (mut v, mut i) = (vec![], if b.first() == Some(&1) { 9 } else { 5 });
    while let Some(n) = b.get(i + 8).map(|n| *n as usize).filter(|_| v.len() < CHAPTERS) { let Some(t) = b.get(i + 9..i + 9 + n) else { break }; v.push((be(b, i, 8) as f64 / 1e7, text::collapse(&String::from_utf8_lossy(t)))); i += 9 + n; }
    v
}
/// The words of a track of chapters, each with when it begins.
fn track(f: &mut File, t: &[u8]) -> Option<Vec<(f64, String)>> {
    let (unit, _) = time(inside(t, &[b"mdia", b"mdhd"])?);
    let l = inside(t, &[b"mdia", b"minf", b"stbl"])?;
    let (stts, stsz, stsc) = (inside(l, &[b"stts"])?, inside(l, &[b"stsz"])?, inside(l, &[b"stsc"])?);
    let (places, wide) = inside(l, &[b"stco"]).map(|b| (b, 4)).or_else(|| inside(l, &[b"co64"]).map(|b| (b, 8)))?;
    let (same, many) = (be(stsz, 4, 4), (be(stsz, 8, 4) as usize).min(CHAPTERS));
    let mut begins = vec![];
    let mut now = 0u64;
    for r in stts.get(8..)?.as_chunks::<8>().0 { for _ in 0..be(r, 0, 4) { if begins.len() >= many { break; } begins.push(now); now = now.saturating_add(be(r, 4, 4)); } }
    let runs: Vec<(u64, u64)> = stsc.get(8..)?.as_chunks::<12>().0.iter().map(|r| (be(r, 0, 4), be(r, 4, 4))).collect();
    let (mut v, mut run) = (vec![], 0);
    for c in 0..(be(places, 4, 4) as usize).min(CHAPTERS) {
        while runs.get(run + 1).is_some_and(|r| r.0 <= c as u64 + 1) { run += 1; }
        let mut at = be(places, 8 + c * wide, wide);
        for _ in 0..runs.get(run)?.1 {
            if v.len() >= begins.len() { return Some(v); }
            let n = if same > 0 { same } else { be(stsz, 12 + v.len() * 4, 4) };
            let b = piece(f, at, n.min(2000)).ok()?;
            let len = be(&b, 0, 2) as usize;
            let w = b.get(2..(2 + len).min(b.len())).unwrap_or(&[]);
            v.push((begins[v.len()] as f64 / unit.max(1.0), text::collapse(&if w.starts_with(&[0xfe, 0xff]) { with(1, w) } else { String::from_utf8_lossy(w).into_owned() })));
            at = at.saturating_add(n);
        }
    }
    Some(v)
}

// ---- Ogg, FLAC, WAV ------------------------------------------------------------------

/// The comments Ogg and FLAC share, the chapters among them.
fn comments(b: &[u8], s: &mut Said) {
    let mut i = 4 + le(b, 0, 4) as usize;
    let (n, mut starts, mut names) = (le(b, i, 4).min(20_000), std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    i += 4;
    for _ in 0..n {
        let l = le(b, i, 4) as usize;
        let Some(c) = b.get(i + 4..).and_then(|x| x.get(..l)) else { break };
        i += 4 + l;
        let c = String::from_utf8_lossy(c);
        let Some((k, v)) = c.split_once('=') else { continue };
        let k = k.to_uppercase();
        if k == "METADATA_BLOCK_PICTURE" { use base64::Engine; if let Ok(p) = base64::engine::general_purpose::STANDARD.decode(v.trim()) { picture(&p, s); } }
        else if let Some(m) = re!(r"\ACHAPTER(\d+)(NAME)?\z").captures(&k) {
            let c = m[1].parse::<u32>().unwrap_or(0);
            if m.get(2).is_some() { names.insert(c, text::collapse(v)); } else { starts.insert(c, v.split(':').try_fold(0.0, |a, x| x.trim().parse::<f64>().map(|x| a * 60.0 + x)).unwrap_or(-1.0)); }
        } else { s.put(&k, v); }
    }
    s.chapters.extend(starts.into_iter().map(|(k, at)| (at, names.remove(&k).unwrap_or_default())));
}
fn picture(b: &[u8], s: &mut Said) {
    let m = 8 + be(b, 4, 4) as usize;
    let d = m.saturating_add(20 + be(b, m, 4) as usize);
    if let Some(p) = b.get(d.saturating_add(4)..).and_then(|x| x.get(..be(b, d, 4) as usize)).filter(|p| !p.is_empty()) { s.cover.get_or_insert_with(|| p.to_vec()); }
}
/// The first two packets, whole.
fn packets(b: &[u8]) -> Res<Vec<Vec<u8>>> {
    let (mut i, mut packs, mut now, mut id) = (0, vec![], vec![], None);
    while packs.len() < 2 && b.get(i..i + 4) == Some(b"OggS") {
        let k = b.get(i + 26).map_or(0, |k| *k as usize);
        let Some(sizes) = b.get(i + 27..i + 27 + k) else { break };
        let mut at = i + 27 + k;
        let own = *id.get_or_insert(le(b, i + 14, 4)) == le(b, i + 14, 4);
        for n in sizes {
            let Some(p) = b.get(at..at + *n as usize) else { return Ok(packs) };
            if own && packs.len() < 2 { now.extend_from_slice(p); if *n < 255 { packs.push(std::mem::take(&mut now)); } }
            at += *n as usize;
        }
        i = at;
    }
    Ok(packs)
}
fn ogg(f: &mut File, all: u64, s: &mut Said) -> Res<()> {
    // the comments are the second packet, on as many pages as it takes
    let mut packs = vec![];
    // almost always at the very beginning; further on only when a cover is among them
    for most in [256 << 10, WORDS] { packs = packets(&piece(f, 0, all.min(most))?)?; if packs.len() == 2 { break; } }
    let first = packs.first().map(Vec::as_slice).unwrap_or(&[]);
    let (hz, skip, before) = if first.starts_with(b"OpusHead") { (48_000, le(first, 10, 2), 8) } else if first.starts_with(b"\x01vorbis") { (le(first, 12, 4), 0, 7) } else { return Ok(()) };
    if let Some(c) = packs.get(1).and_then(|p| p.get(before..)) { comments(c, s); }
    let end = piece(f, all.saturating_sub(70_000), 70_000)?;
    if let Some(p) = end.windows(4).rposition(|w| w == b"OggS") { let n = le(&end, p + 6, 8); if hz > 0 && n < 1 << 60 { s.secs = n.saturating_sub(skip) as f64 / hz as f64; } }
    Ok(())
}
fn flac(f: &mut File, s: &mut Said) -> Res<()> {
    let mut at = 4;
    for _ in 0..1000 {
        let h = piece(f, at, 4)?;
        if h.len() < 4 { break; }
        let n = be(&h, 1, 3);
        match h[0] & 0x7f {
            0 => { let b = piece(f, at + 4, n)?; let hz = be(&b, 10, 3) >> 4; if hz > 0 { s.secs = (be(&b, 13, 5) & 0xf_ffff_ffff) as f64 / hz as f64; } }
            4 => comments(&piece(f, at + 4, n)?, s),
            6 => picture(&piece(f, at + 4, n)?, s),
            _ => {}
        }
        if h[0] & 0x80 != 0 { break; }
        at += 4 + n;
    }
    Ok(())
}
fn wav(f: &mut File, all: u64, s: &mut Said) -> Res<()> {
    let (mut at, mut rate) = (12, 0);
    for _ in 0..1000 {
        let h = piece(f, at, 8)?;
        if h.len() < 8 { break; }
        let n = le(&h, 4, 4);
        match &h[..4] {
            b"fmt " => rate = le(&piece(f, at + 8, 16)?, 8, 4),
            b"data" if rate > 0 => s.secs = n.min(all.saturating_sub(at + 8)) as f64 / rate as f64,
            b"LIST" if n < 1 << 20 => {
                let b = piece(f, at + 8, n)?;
                let mut i = 4;
                while let Some(k) = b.get(i..i + 4) { let l = le(&b, i + 4, 4) as usize; let Some(v) = b.get(i + 8..).and_then(|x| x.get(..l)) else { break }; let key = match k { b"INAM" => "TITLE", b"IART" => "ARTIST", b"IPRD" => "ALBUM", b"ICMT" => "COMMENT", b"ICRD" => "DATE", _ => "" }; if !key.is_empty() { s.put(key, &with(0, v)); } i += 8 + l + (l & 1); }
            }
            _ => {}
        }
        at += 8 + n + (n & 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(k: &[u8], d: &[u8]) -> Vec<u8> { [&(d.len() as u32 + 8).to_be_bytes()[..], k, d].concat() }
    /// A track with this number, of this kind, that names these others as its chapters.
    fn one(n: u32, kind: &[u8], names: &[u32]) -> Vec<u8> {
        let head = [&[0; 12][..], &n.to_be_bytes()].concat();
        [made(b"tkhd", &head), made(b"mdia", &made(b"hdlr", &[&[0; 8][..], kind].concat())), made(b"tref", &made(b"chap", &names.iter().flat_map(|n| n.to_be_bytes()).collect::<Vec<_>>()))].concat()
    }
    fn found(t: &[Vec<u8>]) -> bool { words(&t.iter().map(|t| &t[..]).collect::<Vec<_>>()).is_some() }

    #[test]
    fn the_search_for_the_chapters_has_an_end() {
        let to = |names: &[u32]| vec![one(1, b"soun", names), one(2, b"vide", &[]), one(3, b"text", &[])];
        assert!(found(&to(&[3])) && found(&to(&[2, 9, 3])) && !found(&to(&[2])), "only a track of words will do");
        // nobody has so many: a file made to be compared for hours is left alone
        assert!(!found(&to(&[&[9; 1000][..], &[3]].concat())));
        let mut many: Vec<Vec<u8>> = (10..3000).map(|n| one(n, b"soun", &[3])).collect();
        many.push(one(3, b"text", &[]));
        assert!(!found(&many));
        assert_eq!(list(&[&[0; 5][..], &[0; 9 * (CHAPTERS + 500)]].concat()).len(), CHAPTERS);
    }
}
