//! Labels for spines and shelves as a PDF in real millimetres: one a page for a label printer, or
//! many on an A4 sheet of stickers.
use crate::{catalog, db, isbn, text, App, Error, Reply, Req, Res};
use krilla::{geom::{PathBuilder, Point, Rect}, num::NormalizedF32, page::PageSettings, paint::Fill, color::rgb, surface::Surface, text::{Font, TextDirection}, Document};
use serde_json::{json, Value};

mod scripts;

const REGULAR: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/DejaVuSans-Bold.ttf");
pub(crate) const MM: f32 = 72.0 / 25.4;

/// Name, width, height, then for a sheet: columns, rows, left and top margin, gap between columns.
type Shape = (&'static str, f32, f32, Option<(usize, usize, f32, f32, f32)>);
/// The six sizes Pinakes offers, then the sticker sheets sold for home printers (all A4).
pub const SHAPES: [Shape; 12] = [
    ("25x38", 25.0, 38.0, None), ("50x25", 50.0, 25.0, None), ("70x36", 70.0, 36.0, None), ("25x40", 25.0, 40.0, None), ("34x48", 34.0, 48.0, None), ("52x30", 52.0, 30.0, None),
    ("a4-3x8", 70.0, 36.0, Some((3, 8, 0.0, 4.5, 0.0))), ("a4-3x7", 63.5, 38.1, Some((3, 7, 7.2, 15.15, 2.55))), ("a4-2x7", 99.1, 38.1, Some((2, 7, 4.65, 15.15, 2.5))),
    ("a4-4x10", 52.5, 29.7, Some((4, 10, 0.0, 0.0, 0.0))), ("a4-5x13", 38.1, 21.2, Some((5, 13, 4.7, 10.7, 2.5))), ("a4-4x12", 45.7, 21.2, Some((4, 12, 9.85, 21.3, 2.5))),
];

enum Block { Text(String, bool), Large(String), Bars(Vec<u8>), Qr(qrcodegen::QrCode) }
/// What a label says, each line with its share of the height.
type Label = Vec<(Block, f32)>;

fn code128(own: String) -> (String, Vec<u8>) {
    let e = barcoders::sym::code128::Code128::new(format!("\u{181}{own}")).map(|e| e.encode()).unwrap_or_default();
    (own, e)
}
/// The bars a reader understands: the ISBN when there is one, else the number of the item here. One copy among
/// others has its own code, or all of them would answer to the same.
pub fn bars(b: &Value) -> (String, Vec<u8>) {
    if let Some(e) = b["copia"]["etichetta"].as_str().filter(|e| e.is_ascii()) { return code128(e.into()); }
    if b["copie_totali"].as_i64().is_some_and(|n| n > 1) { if let Some(k) = b["copia"]["codice"].as_str() { return code128(k.into()); } }
    let code = b["isbn13"].as_str().or(b["ean"].as_str()).filter(|c| c.len() == 13).map(String::from).or_else(|| b["isbn10"].as_str().and_then(isbn::to13));
    // EAN13 takes the twelve digits and adds the check digit itself
    if let Some((c, e)) = code.and_then(|c| barcoders::sym::ean13::EAN13::new(&c[..12]).ok().map(|e| (c, e))) {
        return (c, e.encode());
    }
    code128(format!("LIB-{:06}", b["id"].as_i64().unwrap_or(0)))
}

fn place(b: &Value) -> String {
    let p = b["posizione"].as_str().unwrap_or("");
    // the number on the shelf is the one of the first copy
    if b["copia"]["prima"] == 0 { return if b["copia"]["propria"].is_null() { p.into() } else { b["copia"]["scaffale_"]["percorso"].as_str().unwrap_or("").into() }; }
    match b["posizione_progressiva"].as_i64() { Some(n) if !p.is_empty() => format!("{p} · {n}"), _ => p.into() }
}

/// A code given here, as bars or as a square; `link` is what a device at home opens, and is not written under it.
fn mark(l: &mut Label, own: String, qr: Option<&str>) -> Res<()> {
    let (c, b, w) = match qr {
        Some(link) => { let q = crate::home::squares(&format!("{link}{own}"))?; (own, Block::Qr(q), 4.0) }
        None => { let (c, e) = code128(own); (c, Block::Bars(e), 3.0) }
    };
    l.push((b, w));
    l.push((Block::Text(c, false), 0.7));
    Ok(())
}

/// A shelf as it always was; a room or a box says its own name large, and where it stands.
fn shelf(p: &Value) -> Label {
    let t = |k: &str| p[k].as_str().unwrap_or("").to_string();
    let lines = if p["tipo"] == "scaffale" || p["tipo"] == "mensola" { vec![(t("stanza"), false, 0.8), (t("scaffale"), true, 1.8), (t("mensola"), true, 1.2)] }
        else { vec![(t("percorso").strip_suffix(&t("nome")).unwrap_or("").trim_end_matches(" · ").into(), false, 0.8), (t("nome"), true, 1.8)] };
    lines.into_iter().filter(|x| !x.0.is_empty()).map(|(t, b, w)| (Block::Text(t, b), w)).collect()
}

fn book(b: &Value, show: &dyn Fn(&str) -> bool, name: &str, qr: Option<&str>) -> Res<Label> {
    let mut l: Label = vec![];
    let mut add = |on: bool, t: String, bold: bool, w: f32| if on && !t.is_empty() { l.push((Block::Text(t, bold), w)) };
    add(show("nome"), text::collapse(name), true, 0.8);
    let title = [b["titolo"].as_str().filter(|_| show("titolo")), b["sottotitolo"].as_str().filter(|_| show("sottotitolo"))];
    add(true, title.into_iter().flatten().collect::<Vec<_>>().join(" — "), true, 1.5);
    let who: Vec<&str> = b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == "principale").filter_map(|a| a["nome"].as_str()).collect();
    let by = [who.join(", "), b["editori"][0]["nome"].as_str().unwrap_or("").to_string()];
    add(show("autore"), by.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — "), false, 1.0);
    if show("codice") && qr.is_some() {
        // always the number of the item here: it is what the page is opened by
        let id = b["id"].as_i64().unwrap_or(0);
        mark(&mut l, b["copia"]["codice"].as_str().filter(|_| b["copie_totali"].as_i64().is_some_and(|n| n > 1)).map_or_else(|| format!("LIB-{id:06}"), String::from), qr)?;
    } else if show("codice") {
        let (c, e) = bars(b);
        if !e.is_empty() { l.push((Block::Bars(e), 3.0)) }
        l.push((Block::Text(c, false), 0.7));
    }
    let mut add = |on: bool, t: String, bold: bool, w: f32| if on && !t.is_empty() { l.push((Block::Text(t, bold), w)) };
    add(show("dewey"), b["classificazione_dewey"].as_str().map(|d| format!("Dewey {d}")).unwrap_or_default(), false, 0.7);
    add(show("posizione"), place(b), true, 1.0);
    Ok(l)
}

/// One line of a sheet to read: what it says, whether it is bold, how large, how far from the line above.
pub(crate) type Line = (String, bool, f32, f32);
/// Sheets of paper with words on them, from the top down. What does not fit goes on another one.
pub(crate) fn paper(sheets: &[Vec<Line>]) -> Res<Vec<u8>> {
    let oops = || Error::new(500, "Operazione non riuscita.");
    let f = Fonts::new().ok_or_else(oops)?;
    let (w, h, edge) = (210.0 * MM, 297.0 * MM, 20.0 * MM);
    let mut doc = Document::new();
    for l in sheets {
        let all: Vec<(String, bool, f32, f32)> = l.iter().flat_map(|(t, b, size, gap)| f.wrap(t, *b, *size, w - edge * 2.0).into_iter().enumerate().map(|(i, x)| (x, *b, *size, size * 1.3 + if i == 0 { *gap } else { 0.0 })).collect::<Vec<_>>()).collect();
        let mut left = &all[..];
        while !left.is_empty() {
            let mut p = doc.start_page_with(PageSettings::from_wh(w, h).ok_or_else(oops)?);
            let mut s = p.surface();
            s.set_fill(Some(Fill { paint: rgb::Color::new(0, 0, 0).into(), opacity: NormalizedF32::ONE, rule: Default::default() }));
            let mut y = edge;
            while let Some((t, bold, size, step)) = left.first().filter(|x| y + x.3 <= h - edge) {
                y += step;
                f.draw(&mut s, Point::from_xy(edge, y), *bold, *size, t);
                left = &left[1..];
            }
            s.finish();
            p.finish();
        }
    }
    doc.finish().map_err(|_| oops())
}

pub(crate) struct Fonts(pub(crate) Font, pub(crate) Font, ttf_parser::Face<'static>, ttf_parser::Face<'static>);

impl Fonts {
    pub(crate) fn new() -> Option<Self> {
        Some(Fonts(Font::new(REGULAR.to_vec().into(), 0)?, Font::new(BOLD.to_vec().into(), 0)?, ttf_parser::Face::parse(REGULAR, 0).ok()?, ttf_parser::Face::parse(BOLD, 0).ok()?))
    }
    pub(crate) fn width(&self, t: &str, bold: bool, size: f32) -> f32 {
        let f = if bold { &self.3 } else { &self.2 };
        t.chars().map(|c| if scripts::chinese(c) { f.units_per_em() as f32 } else { f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(1200) as f32 }).sum::<f32>() / f.units_per_em() as f32 * size
    }
    /// Breaks between words, and inside one only when it is longer than the line.
    pub(crate) fn wrap(&self, t: &str, bold: bool, size: f32, max: f32) -> Vec<String> {
        let mut out: Vec<String> = vec![String::new()];
        for w in t.split_whitespace() {
            let last = out.last_mut().unwrap();
            let joined = if last.is_empty() { w.to_string() } else { format!("{last} {w}") };
            if self.width(&joined, bold, size) <= max { *last = joined; continue }
            if !last.is_empty() { out.push(String::new()) }
            for c in w.chars() {
                let last = out.last_mut().unwrap();
                if !last.is_empty() && self.width(&format!("{last}{c}"), bold, size) > max { out.push(c.into()) } else { last.push(c) }
            }
        }
        out
    }
    /// The largest size at which the text stays in its box.
    fn fit(&self, t: &str, bold: bool, w: f32, h: f32, most: f32) -> (f32, Vec<String>) {
        let mut size = (h * 0.8).min(most);
        loop {
            let l = self.wrap(t, bold, size, w);
            let whole = t.split(|c: char| c.is_whitespace() || scripts::chinese(c)).all(|x| self.width(x, bold, size) <= w);
            if (l.len() as f32 * size * 1.18 <= h && (whole || size <= 5.0)) || size <= 3.0 { return (size, l) }
            size -= 0.25;
        }
    }
}

fn draw(s: &mut Surface, f: &Fonts, l: &Label, x: f32, y: f32, w: f32, h: f32) {
    let pad = (w.min(h) * 0.06).clamp(1.0 * MM, 3.0 * MM);
    let (x, y, w, h) = (x + pad, y + pad, w - pad * 2.0, h - pad * 2.0);
    let gap = h * 0.03;
    // on a wide label the square stands beside the words, or it would be too small to read
    if w > h * 1.3 {
        if let Some(i) = l.iter().position(|b| matches!(b.0, Block::Qr(_))).filter(|_| l.len() > 1) {
            square(s, &l[i].0, x, y, h, h);
            let words: Vec<_> = l.iter().enumerate().filter(|(n, _)| *n != i).map(|x| x.1).collect();
            return lines(s, f, &words, x + h + gap, y, w - h - gap, h);
        }
    }
    lines(s, f, &l.iter().collect::<Vec<_>>(), x, y, w, h);
}

fn square(s: &mut Surface, b: &Block, x: f32, y: f32, w: f32, h: f32) {
    let Block::Qr(q) = b else { return };
    // four empty modules on each side, as the readers want
    let m = w.min(h) / (q.size() + 8) as f32;
    let (x, y) = (x + (w - w.min(h)) / 2.0, y + (h - w.min(h)) / 2.0);
    let mut p = PathBuilder::new();
    for r in 0..q.size() {
        let mut c = 0;
        while c < q.size() {
            // dark ones side by side are drawn as one: no hairline between them
            let n = (c..q.size()).take_while(|i| q.get_module(*i, r)).count() as i32;
            if n > 0 { if let Some(b) = Rect::from_xywh(x + (4 + c) as f32 * m, y + (4 + r) as f32 * m, n as f32 * m, m) { p.push_rect(b) } }
            c += n.max(1);
        }
    }
    if let Some(p) = p.finish() { s.draw_path(&p) }
}

fn lines(s: &mut Surface, f: &Fonts, l: &[&(Block, f32)], x: f32, mut y: f32, w: f32, h: f32) {
    let gap = h * 0.03;
    let free = h - gap * (l.len().max(1) - 1) as f32;
    let total: f32 = l.iter().map(|b| b.1).sum();
    for (b, weight) in l {
        let bh = free * weight / total;
        match b {
            Block::Text(t, _) | Block::Large(t) => {
                // the number of a box is read from the other side of a room: as tall as its share of the label lets it be
                let (bold, most) = match b { Block::Text(_, bold) => (bold, 28.0), _ => (&true, bh) };
                let (size, lines) = f.fit(t, *bold, w, bh, most);
                let step = size * 1.18;
                let max = ((bh / step).floor() as usize).max(1);
                let mut top = y + (bh - step * lines.len().min(max) as f32) / 2.0 + size * 0.93;
                for line in lines.iter().take(max) {
                    let at = x + (w - f.width(line, *bold, size)) / 2.0;
                    f.draw(s, Point::from_xy(at, top), *bold, size, line);
                    top += step;
                }
            }
            Block::Qr(_) => square(s, b, x, y, w, bh),
            Block::Bars(e) => {
                // ten empty modules on each side: without them a reader sees nothing
                let m = w / (e.len() + 20) as f32;
                let mut p = PathBuilder::new();
                let mut i = 0;
                while i < e.len() {
                    let n = e[i..].iter().take_while(|v| **v == 1).count();
                    if n > 0 { if let Some(r) = Rect::from_xywh(x + (10 + i) as f32 * m, y, n as f32 * m, bh) { p.push_rect(r) } }
                    i += n.max(1);
                }
                if let Some(p) = p.finish() { s.draw_path(&p) }
            }
        }
        y += bh + gap;
    }
}

pub fn pdf(app: &App, r: &Req) -> Res<Reply> {
    // asked before the library is held: the settings of the network are in it
    let link = if r.q("codice") == "qr" || r.q("cosa") == "scatole" { Some(crate::home::link(app)) } else { None };
    let qr = link.as_deref();
    let c = app.db();
    let bad = |k: &str| Error::new(422, "Valore non valido.").with(json!({ "field": k }));
    let (w, h, sheet) = match r.q("misura") {
        "" => (25.0, 38.0, None),
        "altra" => {
            let n = |k: &str| r.q(k).replace(',', ".").parse::<f32>().ok().filter(|v| (10.0..=200.0).contains(v)).ok_or_else(|| Error::new(422, "Scegli misure tra 10 e 200 millimetri.").with(json!({ "field": k })));
            (n("larghezza")?, n("altezza")?, None)
        }
        n => SHAPES.iter().find(|s| s.0 == n).map(|s| (s.1, s.2, s.3)).ok_or_else(|| bad("misura"))?,
    };
    let labels: Vec<Label> = if r.q("cosa") == "scaffali" {
        let only: Vec<&str> = r.q("ids").split(',').filter(|s| !s.is_empty()).collect();
        let all = catalog::entities(&c, "shelves", "", true)?["items"].as_array().cloned().unwrap_or_default();
        // of all of them, the ones things are put on: not a room that holds only bookcases
        let used: std::collections::HashSet<i64> = c.prepare("SELECT posizione_id FROM libri WHERE posizione_id IS NOT NULL UNION SELECT posizione_id FROM copie WHERE posizione_id IS NOT NULL")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let wanted = |p: &Value| if only.is_empty() { p["id"].as_i64().is_some_and(|i| used.contains(&i)) || !all.iter().any(|x| x["parent_id"] == p["id"]) } else { only.contains(&p["id"].to_string().as_str()) };
        all.iter().filter(|p| wanted(p)).map(|p| {
            let mut l = shelf(p);
            if !r.q("codice").is_empty() { mark(&mut l, crate::desk::place_code(p["id"].as_i64().unwrap_or(0)), qr)?; }
            Ok(l)
        }).collect::<Res<_>>()?
    } else if r.q("cosa") == "scatole" {
        // the boxes of a move: always with the square, which is how the place that a box is gets read
        crate::moving::stickers(&c, r.q("trasloco").parse().unwrap_or(0), &r.q("ids").split(',').filter_map(|i| i.parse().ok()).collect::<Vec<i64>>())?.into_iter().map(|(number, words, code)| {
            let mut l: Label = words.into_iter().filter(|x| !x.0.is_empty()).map(|(t, b, w)| (Block::Text(t, b), w)).collect();
            l.insert(l.len().min(1), (Block::Large(number.to_string()), 3.0));
            mark(&mut l, code, qr)?;
            Ok(l)
        }).collect::<Res<_>>()?
    } else if r.q("cosa") == "tessere" {
        let name = db::setting(&c, "nome")?.unwrap_or_default();
        r.q("ids").split(',').filter_map(|i| i.parse().ok()).map(|i| {
            let p = crate::people::get(&c, i)?;
            let mut l: Label = [(text::collapse(&name), false, 0.8), (p["nome"].as_str().unwrap_or("").to_string(), true, 1.6)].into_iter().filter(|x| !x.0.is_empty()).map(|(t, b, w)| (Block::Text(t, b), w)).collect();
            mark(&mut l, crate::people::code(i), qr)?;
            Ok(l)
        }).collect::<Res<_>>()?
    } else {
        let show = |k: &str| r.query.get("mostra").is_none_or(|m| m.split(',').any(|x| x == k));
        let name = db::setting(&c, "nome")?.unwrap_or_default();
        let one = r.q("copia").parse::<i64>().ok();
        let mut v = vec![];
        for b in catalog::list(&c, r, true)?["items"].as_array_mut().unwrap().iter_mut().filter(|b| b["is_desiderata"] != 1) {
            let copies = crate::exemplars::list(&c, b["id"].as_i64().unwrap_or(0))?;
            for k in copies.into_iter().filter(|k| match one { Some(i) => k["id"] == i, None => k["prima"] == 1 || r.q("copie") == "1" }) {
                b["copia"] = k;
                v.push(book(b, &show, &name, qr)?);
            }
        }
        v.retain(|l| !l.is_empty());
        v
    };
    if labels.is_empty() {
        return Err(Error::new(422, "Non c'è nessuna etichetta da stampare."));
    }
    if labels.len() > 10_000 {
        return Err(Error::new(422, "Troppe etichette in una volta: scegli meno libri."));
    }
    let oops = || Error::new(500, "Operazione non riuscita.");
    let f = Fonts::new().ok_or_else(oops)?;
    let mut doc = Document::new();
    let black = || Some(Fill { paint: rgb::Color::new(0, 0, 0).into(), opacity: NormalizedF32::ONE, rule: Default::default() });
    match sheet {
        None => for l in &labels {
            let mut p = doc.start_page_with(PageSettings::from_wh(w * MM, h * MM).ok_or_else(oops)?);
            let mut s = p.surface();
            s.set_fill(black());
            draw(&mut s, &f, l, 0.0, 0.0, w * MM, h * MM);
            s.finish();
            p.finish();
        },
        Some((cols, rows, left, top, gap)) => {
            // a sheet already begun: the first free sticker is not always the first one
            let skip = r.q("salta").parse::<usize>().unwrap_or(0).min(cols * rows - 1);
            let cells: Vec<Option<&Label>> = std::iter::repeat_n(None, skip).chain(labels.iter().map(Some)).collect();
            for page in cells.chunks(cols * rows) {
                let mut p = doc.start_page_with(PageSettings::from_wh(210.0 * MM, 297.0 * MM).ok_or_else(oops)?);
                let mut s = p.surface();
                s.set_fill(black());
                for (i, l) in page.iter().enumerate() {
                    let Some(l) = l else { continue };
                    draw(&mut s, &f, l, (left + (i % cols) as f32 * (w + gap)) * MM, (top + (i / cols) as f32 * h) * MM, w * MM, h * MM);
                }
                s.finish();
                p.finish();
            }
        }
    }
    let bytes = doc.finish().map_err(|_| oops())?;
    Ok(Reply::File { name: format!("etichette-{}.pdf", catalog::today()), mime: "application/pdf".into(), bytes })
}
