//! PDF pages drawn and read here, so that they look the same on every computer and a page knows which one it is.
use crate::{ebook::{Info, WHOLE}, isbn, text, Error, Res};
use hayro::{hayro_interpret::{self as hi, hayro_syntax::Pdf, font::Glyph, BlendMode, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterSettings, Paint, PathDrawMode}, vello_cpu::kurbo::{Affine, BezPath, Point, Rect}};
use serde_json::{json, Map};
use std::{path::Path, sync::Arc};

fn odd() -> Error { Error::new(422, "Il file è illeggibile o danneggiato.") }

/// A file as it was at a moment, kept while its pages are turned.
#[derive(Clone)]
pub struct Bytes(pub Arc<Vec<u8>>);
struct Shared(Arc<Vec<u8>>);
impl AsRef<[u8]> for Shared { fn as_ref(&self) -> &[u8] { &self.0 } }

pub fn load(path: &Path) -> Res<Bytes> {
    if std::fs::metadata(path)?.len() > WHOLE { return Err(Error::new(413, "Il PDF è troppo grande per il lettore interno: aprilo con un altro programma.")); }
    Ok(Bytes(Arc::new(std::fs::read(path)?)))
}
fn open(b: &Bytes) -> Res<Pdf> {
    Pdf::new(Arc::new(Shared(b.0.clone()))).map_err(|e| match e { hi::hayro_syntax::LoadPdfError::Decryption(_) => Error::new(422, "Il PDF è protetto da password.").with(json!({ "protetto": true })), _ => odd() })
}
pub fn pages(b: &Bytes) -> Res<usize> { Ok(open(b)?.pages().len()) }

/// A page as a picture, `wide` points across.
pub fn page(b: &Bytes, n: usize, wide: u32) -> Res<Vec<u8>> {
    let pdf = open(b)?;
    let p = pdf.pages().get(n).ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
    let (w, h) = p.render_dimensions();
    if !(w > 0.0 && h > 0.0) { return Err(odd()); }
    // a page as long as a street must not fill the memory
    let k = (wide.clamp(60, 3000) as f32 / w).min(6000.0 / h).min(6000.0 / w);
    let set = hayro::RenderSettings { x_scale: k, y_scale: k, bg_color: hayro::vello_cpu::color::palette::css::WHITE, ..Default::default() };
    hayro::render(p, &InterpreterSettings::default(), &set).into_png().map_err(|_| odd())
}

/// The words of a page, with where each letter stands: from 0 to 1 across and down.
pub struct Words { pub text: String, pub at: Vec<[f32; 4]> }
struct Letters { v: Vec<(char, Rect, f64)> }
impl<'a> Device<'a> for Letters {
    fn set_soft_mask(&mut self, _: Option<hi::SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'a>, _: &PathDrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<hi::SoftMask<'a>>, _: BlendMode) {}
    fn draw_glyph(&mut self, g: &Glyph<'a>, t: Affine, own: Affine, _: &Paint<'a>, _: &GlyphDrawMode) {
        if self.v.len() > 200_000 { return; }
        let Some(c) = g.as_unicode() else { return };
        let m = t * own;
        // a letter is a thousand units tall: from its line down to its tail, and up to its head
        let wide = match g { Glyph::Outline(o) => { use hayro::vello_cpu::kurbo::Shape; let b = o.outline().bounding_box(); if b.width() > 0.0 { b.x1 } else { 250.0 } } _ => 500.0 };
        let (a, z) = (m * Point::new(0.0, -200.0), m * Point::new(wide, 800.0));
        self.v.push((c, Rect::from_points(a, z), (m * Point::ORIGIN).y));
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: Affine) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
fn letters(pdf: &Pdf, n: usize) -> Words {
    let mut out = Words { text: String::new(), at: vec![] };
    let Some(p) = pdf.pages().get(n) else { return out };
    let (w, h) = p.render_dimensions();
    let first = hi::util::PageExt::initial_transform(p, true);
    let mut c = Context::new(first, Rect::new(0.0, 0.0, w as f64, h as f64), p.xref(), InterpreterSettings::default());
    let mut d = Letters { v: vec![] };
    hi::interpret_page(p, &mut c, &mut d);
    let mut last: Option<(Rect, f64)> = None;
    for (ch, r, line) in d.v {
        // the spaces are often not written: they are where the letters are apart
        if let Some((l, y)) = last {
            let tall = r.height().max(1.0);
            let gap = if (line - y).abs() > tall * 0.5 { Some('\n') } else if (r.x0 - l.x1) > tall * 0.18 { Some(' ') } else { None };
            if let Some(g) = gap { if !out.text.ends_with([' ', '\n']) && !ch.is_whitespace() { out.text.push(g); out.at.push([0.0; 4]); } }
        }
        out.text.push(ch);
        out.at.push([(r.x0 / w as f64) as f32, (r.y0 / h as f64) as f32, (r.x1 / w as f64) as f32, (r.y1 / h as f64) as f32]);
        last = Some((r, line));
    }
    out
}
pub fn words(b: &Bytes, n: usize) -> Res<Words> { Ok(letters(&open(b)?, n)) }
/// The words of all the pages, one after the other, until `see` says that it is enough.
pub fn each(b: &Bytes, see: impl FnMut(usize, Words) -> bool) -> Res<()> { each_from(b, 0, see) }
/// The same from the page `first` on, for who reads a long file in more than one sitting.
pub fn each_from(b: &Bytes, first: usize, mut see: impl FnMut(usize, Words) -> bool) -> Res<()> {
    let pdf = open(b)?;
    for n in first..pdf.pages().len() { if !see(n, letters(&pdf, n)) { break; } }
    Ok(())
}

/// Text in a PDF is in one of two alphabets.
fn said(b: &Option<Vec<u8>>) -> Option<String> {
    let b = b.as_ref()?;
    let s = if b.starts_with(&[0xfe, 0xff]) { encoding_rs::UTF_16BE.decode_without_bom_handling(&b[2..]).0.into_owned() } else { match std::str::from_utf8(b) { Ok(s) => s.trim_start_matches('\u{feff}').into(), Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned() } };
    Some(text::collapse(&s.replace('\0', ""))).filter(|s| !s.is_empty())
}
/// What a PDF says of itself is little, and often it is the name of the program that made it.
pub fn info(path: &Path) -> Info {
    let read = || -> Res<Info> {
        let b = load(path)?;
        let pdf = open(&b)?;
        let (d, mut m) = (pdf.metadata(), Map::new());
        let good = |s: &String| !re!(r"(?i)^(untitled|senza titolo|microsoft word|document\d*|print|title)|\.(docx?|indd|qxp|qxd|pdf|tex|dvi|rtf|odt)$").is_match(s);
        if let Some(t) = said(&d.title).filter(good) { m.insert("titolo".into(), json!(t)); }
        if let Some(a) = said(&d.author).filter(|a| good(a) && a.chars().count() < 200) { m.insert("autori".into(), json!(crate::names::split(&a).into_iter().map(|n| json!({ "nome": n, "ruolo": "principale" })).collect::<Vec<_>>())); }
        let n = pdf.pages().len();
        m.insert("numero_pagine".into(), json!(n));
        // the code is on one of the first pages, or on the last
        for i in (0..n.min(8)).chain(n.saturating_sub(1).max(8)..n) {
            if let Some(c) = isbn::in_text(&letters(&pdf, i).text, 20).into_iter().find_map(|x| x.1).filter(|c| isbn::typed(c).is_some()) { let (a, z) = isbn::variants(&c); if let Some(z) = z { m.insert("isbn13".into(), json!(z)); } else { m.insert("isbn10".into(), json!(a)); } break; }
        }
        let cover = page(&b, 0, 900).ok();
        Ok(Info { item: m, cover, ..Info::default() })
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)) { Ok(Ok(i)) => i, Ok(Err(e)) => Info { locked: e.data["protetto"] == true, ..Info::default() }, Err(_) => Info::default() }
}
