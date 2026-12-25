//! The library on paper: a catalogue in order of author, place or genre, and an inventory with what things are worth,
//! as a PDF; the catalogue also as one page for a browser.
use crate::{catalog, db, exemplars, labels::{Fonts, MM}, names, pictures, text, words::Words, App, Error, Reply, Req, Res};
use krilla::{geom::{PathBuilder, Point, Rect, Size, Transform}, image::Image, num::NormalizedF32, page::PageSettings, paint::Fill, color::rgb, text::TextDirection, Document};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// More than these would be hundreds of pages, or a file nobody opens.
const MOST: usize = 20_000;
const WITH_COVERS: usize = 3_000;

struct Group { name: String, items: Vec<Value> }
struct Book { title: String, groups: Vec<Group>, n: usize, w: Words, covers: bool }

fn str<'a>(b: &'a Value, k: &str) -> &'a str { b[k].as_str().unwrap_or("") }
fn joined(v: impl IntoIterator<Item = String>, by: &str) -> String { v.into_iter().map(|s| text::collapse(&s)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(by) }

fn gather(c: &Connection, r: &Req, inventory: bool) -> Res<Book> {
    let w = Words::of(c)?;
    let covers = !inventory && r.q("copertine") == "1";
    let mut items = catalog::list(c, r, true)?["items"].as_array_mut().map(std::mem::take).unwrap_or_default();
    items.retain(|b| b["is_desiderata"] != 1 || !inventory && r.q("con_desiderata") == "1");
    if items.is_empty() { return Err(Error::new(422, "Non c’è niente da stampare.")); }
    if items.len() > if covers { WITH_COVERS } else { MOST } { return Err(Error::new(422, if covers { "Sono troppi libri per un catalogo con le copertine: scegline meno, o stampalo senza." } else { "Sono troppi libri per una stampa sola: scegline meno." })); }
    let by = match r.q("ordine") { "" => "autore", k @ ("autore" | "posizione" | "genere") => k, _ => return Err(Error::new(422, "Valore non valido.").with(json!({ "field": "ordine" }))) };
    let genres: BTreeMap<i64, String> = catalog::rows(c, "WITH RECURSIVE t(id, p) AS (SELECT id, nome FROM generi WHERE parent_id IS NULL UNION SELECT g.id, t.p || ' › ' || g.nome FROM generi g JOIN t ON g.parent_id = t.id) SELECT id, p FROM t", &[])?
        .into_iter().map(|g| (g["id"].as_i64().unwrap_or(0), str(&g, "p").to_string())).collect();
    let danish = w.lang == "da";
    // what has no author, place or genre comes last
    let mut all: BTreeMap<(bool, String, String), Vec<Value>> = BTreeMap::new();
    let n = items.len();
    for b in items {
        let name = match by {
            "autore" => b["autori"].as_array().and_then(|a| ["principale", "co-autore"].iter().find_map(|r| a.iter().find(|a| a["ruolo"] == *r))).map(|a| names::invert(Some(str(a, "pseudonimo")).filter(|p| !p.is_empty()).unwrap_or(str(a, "nome")))).unwrap_or_default(),
            "genere" => b["genere_id"].as_i64().and_then(|g| genres.get(&g).cloned()).unwrap_or_default(),
            _ => str(&b, "posizione").to_string(),
        };
        all.entry((name.is_empty(), text::sort_key(&name, danish), name)).or_default().push(b);
    }
    let none = match by { "autore" => w.say("Senza autore"), "genere" => w.say("Senza genere"), _ => w.say("Senza posizione") };
    let mut groups: Vec<Group> = all.into_iter().map(|((_, _, name), items)| Group { name: if name.is_empty() { none.clone() } else { name }, items }).collect();
    for g in &mut groups { g.items.sort_by_cached_key(|b| (text::sort_key(str(b, "titolo"), danish), b["id"].as_i64())); }
    let title = db::setting(c, "nome")?.filter(|s| !s.is_empty()).unwrap_or_else(|| w.say("La mia biblioteca"));
    Ok(Book { title, groups, n, w, covers })
}

pub(crate) fn who(b: &Value) -> String { joined(b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == "principale" || a["ruolo"] == "co-autore").map(|a| str(a, "nome").to_string()), ", ") }
pub(crate) fn title(b: &Value) -> String { joined([str(b, "titolo").into(), str(b, "sottotitolo").into()], ". ") }
/// Publisher and year, code, place.
pub(crate) fn about(b: &Value) -> String {
    let code = ["isbn13", "isbn10", "ean"].iter().map(|k| str(b, k)).find(|s| !s.is_empty()).unwrap_or("").to_string();
    let made = joined([str(&b["editori"][0], "nome").to_string(), b["anno_pubblicazione"].as_i64().map(|y| y.to_string()).unwrap_or_default()], ", ");
    joined([made, code, str(b, "posizione").into()], " — ")
}
fn head(b: &Book) -> String { format!("{} · {}", b.w.day(&catalog::today()), b.w.say("Titoli: {n}").replace("{n}", &b.n.to_string())) }

// ---- a page for the browser --------------------------------------------------

pub fn page(app: &App, r: &Req) -> Res<Reply> {
    let b = { let c = app.db(); gather(&c, r, false)? };
    let e = |s: &str| html_escape::encode_quoted_attribute(s).into_owned();
    let mut out = format!("<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
        <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:\"><title>{t}</title>\n<style>\
        body{{font:16px/1.45 Georgia,serif;color:#1a1a1a;background:#fff;max-width:46rem;margin:2rem auto;padding:0 1rem}}h1{{margin:0}}h2{{font-size:1.15rem;margin:2rem 0 .5rem;border-bottom:1px solid #999;break-after:avoid}}\
        ul{{list-style:none;margin:0;padding:0}}li{{display:flex;gap:.8rem;margin:.6rem 0;break-inside:avoid}}img{{width:3.2rem;height:auto;align-self:flex-start}}p{{margin:0}}small{{color:#555}}@media print{{body{{margin:0;max-width:none;font-size:11pt}}}}</style></head>\n<body><h1>{t}</h1><p>{h}</p>\n",
        e(&b.w.lang), t = e(&b.title), h = e(&head(&b)));
    for g in &b.groups {
        out += &format!("<section><h2>{}</h2><ul>\n", e(&g.name));
        for i in &g.items {
            let pic = i["copertina"].as_str().filter(|_| b.covers).and_then(|n| pictures::tiny(app, n)).map(|(p, ..)| { use base64::Engine; format!("<img alt=\"\" src=\"data:image/jpeg;base64,{}\">", base64::engine::general_purpose::STANDARD.encode(p)) }).unwrap_or_default();
            let wish = if i["is_desiderata"] == 1 { format!(" <small>({})</small>", e(&b.w.say("Desiderio"))) } else { String::new() };
            out += &format!("<li>{pic}<div><p><b>{}</b>{wish}</p><p>{}</p><p><small>{}</small></p></div></li>\n", e(&title(i)), e(&who(i)), e(&about(i)));
        }
        out += "</ul></section>\n";
    }
    out += "</body></html>\n";
    Ok(Reply::File { name: format!("pinakes-{}.html", catalog::today()), mime: "text/html; charset=utf-8".into(), bytes: out.into_bytes() })
}

// ---- on paper ----------------------------------------------------------------

const W: f32 = 210.0 * MM;
const H: f32 = 297.0 * MM;
const SIDE: f32 = 15.0 * MM;
const FOOT: f32 = H - 18.0 * MM;
const WIDE: f32 = W - SIDE * 2.0;

enum Ink { Text(f32, f32, f32, bool, bool, String), Rule(f32), Cover(f32, f32, f32, f32, Image) }
/// Things are laid on the pages first, and drawn when it is known how many pages there are.
struct Paper { f: Fonts, pages: Vec<Vec<Ink>>, y: f32, top: Option<[String; 4]> }

/// The columns of the inventory: item, state, price, value. The last two end where these say.
const COLS: [f32; 4] = [SIDE, SIDE + WIDE * 0.52, SIDE + WIDE * 0.86, SIDE + WIDE];

impl Paper {
    fn put(&mut self, i: Ink) { self.pages.last_mut().unwrap().push(i) }
    fn turn(&mut self) {
        self.pages.push(vec![]);
        self.y = SIDE;
        if let Some(t) = self.top.clone() { self.row(&t, 8.0, true, 0.0); self.put(Ink::Rule(self.y - 2.0)); self.y += 3.0; }
    }
    /// What is this tall goes on the next page when it does not fit in this one.
    fn room(&mut self, h: f32) { if self.y + h > FOOT { self.turn() } }
    fn text(&mut self, t: &str, x: f32, w: f32, size: f32, bold: bool, gray: bool) {
        for l in self.f.wrap(t, bold, size, w).into_iter().filter(|l| !l.is_empty()) {
            self.room(size * 1.3);
            self.y += size;
            self.put(Ink::Text(x, self.y, size, bold, gray, l));
            self.y += size * 0.3;
        }
    }
    fn tall(&self, t: &str, w: f32, size: f32, bold: bool) -> f32 { if t.is_empty() { 0.0 } else { self.f.wrap(t, bold, size, w).len() as f32 * size * 1.3 } }
    fn row(&mut self, t: &[String; 4], size: f32, bold: bool, gap: f32) {
        let y = self.y;
        self.text(&t[1], COLS[1], COLS[2] - COLS[1] - 18.0 * MM, size, bold, false);
        let state = self.y;
        self.y = y;
        for (i, right) in [(2, COLS[2]), (3, COLS[3])] { let x = right - self.f.width(&t[i], bold, size); if !t[i].is_empty() { self.put(Ink::Text(x, y + size, size, bold, false, t[i].clone())); } }
        self.text(&t[0], COLS[0], COLS[1] - COLS[0] - 4.0 * MM, size, bold, false);
        self.y = self.y.max(state).max(y + size * 1.3) + gap;
    }
    fn finish(self, name: String) -> Res<Reply> {
        let oops = || Error::new(500, "Operazione non riuscita.");
        let fill = |g: u8| Some(Fill { paint: rgb::Color::new(g, g, g).into(), opacity: NormalizedF32::ONE, rule: Default::default() });
        let mut doc = Document::new();
        let n = self.pages.len();
        for (i, page) in self.pages.into_iter().enumerate() {
            let mut p = doc.start_page_with(PageSettings::from_wh(W, H).ok_or_else(oops)?);
            let mut s = p.surface();
            let foot = format!("{} / {n}", i + 1);
            let at = (W - self.f.width(&foot, false, 8.0)) / 2.0;
            for ink in page.into_iter().chain([Ink::Text(at, H - 10.0 * MM, 8.0, false, true, foot)]) {
                match ink {
                    Ink::Text(x, y, size, bold, gray, t) => { s.set_fill(fill(if gray { 90 } else { 0 })); s.draw_text(Point::from_xy(x, y), if bold { self.f.1.clone() } else { self.f.0.clone() }, size, &t, false, TextDirection::Auto); }
                    Ink::Rule(y) => {
                        s.set_fill(fill(150));
                        let mut l = PathBuilder::new();
                        if let Some(r) = Rect::from_xywh(SIDE, y, WIDE, 0.5) { l.push_rect(r); }
                        if let Some(l) = l.finish() { s.draw_path(&l); }
                    }
                    Ink::Cover(x, y, w, h, i) => if let Some(z) = Size::from_wh(w, h) { s.push_transform(&Transform::from_translate(x, y)); s.draw_image(i, z); s.pop(); },
                }
            }
            s.finish();
            p.finish();
        }
        Ok(Reply::File { name, mime: "application/pdf".into(), bytes: doc.finish().map_err(|_| oops())? })
    }
}

pub fn pdf(app: &App, r: &Req) -> Res<Reply> {
    lay(app, r)?.finish(format!("{}-{}.pdf", if r.q("cosa") == "inventario" { "inventario" } else { "catalogo" }, catalog::today()))
}

fn lay(app: &App, r: &Req) -> Res<Paper> {
    let inventory = r.q("cosa") == "inventario";
    // the pictures are read when nobody has to wait for the library
    let (b, copies) = {
        let c = app.db();
        let b = gather(&c, r, inventory)?;
        let mut copies: BTreeMap<i64, Vec<Value>> = BTreeMap::new();
        if inventory { for id in b.groups.iter().flat_map(|g| &g.items).filter_map(|i| i["id"].as_i64()) {
            let mut k = exemplars::list(&c, id)?;
            // what is lost is not there to be insured
            k.retain(|k| k["stato"] != "persa");
            for k in &mut k { k["posto"] = catalog::rows(&c, "SELECT trim(p.stanza || ' ' || p.scaffale || ' ' || p.mensola) AS p FROM posizioni p WHERE p.id = coalesce((SELECT posizione_id FROM copie WHERE id = ?1), (SELECT l.posizione_id FROM copie k JOIN libri l ON l.id = k.libro_id WHERE k.id = ?1))", &[Sql::Integer(k["id"].as_i64().unwrap_or(0))])?.first().map(|p| p["p"].clone()).unwrap_or_default(); }
            copies.insert(id, k);
        } }
        (b, copies)
    };
    let mut p = Paper { f: Fonts::new().ok_or_else(|| Error::new(500, "Operazione non riuscita."))?, pages: vec![vec![]], y: SIDE, top: None };
    p.text(&b.title, SIDE, WIDE, 20.0, true, false);
    p.text(&format!("{} · {}", if inventory { b.w.say("Inventario") } else { b.w.say("Catalogo") }, head(&b)), SIDE, WIDE, 10.0, false, true);
    p.y += 10.0;
    if inventory { lay_inventory(&mut p, &b, &copies) } else { lay_catalogue(app, &mut p, &b) }
    Ok(p)
}

fn lay_catalogue(app: &App, p: &mut Paper, b: &Book) {
    for g in &b.groups {
        let mut name = Some(&g.name);
        for i in &g.items {
            let pic = i["copertina"].as_str().filter(|_| b.covers).and_then(|n| pictures::tiny(app, n)).and_then(|(d, w, h)| Some((Image::from_jpeg(d.into(), true).ok()?, w as f32, h as f32)));
            let left = if b.covers { 15.0 * MM } else { 0.0 };
            let (x, w) = (SIDE + left, WIDE - left);
            let wish = if i["is_desiderata"] == 1 { format!(" ({})", b.w.say("Desiderio")) } else { String::new() };
            let lines = [(title(i) + &wish, 10.0, true, false), (who(i), 9.0, false, false), (about(i), 8.0, false, true)];
            let words: f32 = lines.iter().map(|(t, size, bold, _)| p.tall(t, w, *size, *bold)).sum();
            // as wide as the column, but never taller than a book
            let size = pic.as_ref().map(|(_, w, h)| { let k = (12.0 * MM / w).min(18.0 * MM / h); (w * k, h * k) }).unwrap_or_default();
            let h = words.max(size.1);
            // a name does not stay alone at the bottom of a page
            if let Some(n) = name.take() { p.room(28.0 + h); p.y += 6.0; p.text(n, SIDE, WIDE, 12.0, true, false); p.put(Ink::Rule(p.y)); p.y += 6.0; }
            p.room(h);
            let top = p.y;
            if let Some((i, ..)) = pic { p.put(Ink::Cover(SIDE, top, size.0, size.1, i)); }
            for (t, size, bold, gray) in &lines { p.text(t, x, w, *size, *bold, *gray); }
            p.y = p.y.max(top + size.1) + 6.0;
        }
    }
}

fn lay_inventory(p: &mut Paper, b: &Book, copies: &BTreeMap<i64, Vec<Value>>) {
    let w = &b.w;
    let head = [w.say("Titolo"), w.say("Stato e posizione"), w.say("Prezzo"), w.say("Valore")];
    p.row(&head, 8.0, true, 0.0);
    p.put(Ink::Rule(p.y - 2.0));
    p.y += 3.0;
    p.top = Some(head);
    let money = |n: Option<f64>| n.map(|n| w.money(n)).unwrap_or_default();
    let (mut paid, mut worth, mut sure, mut unknown, mut count) = (0.0, 0.0, 0.0, 0, 0);
    for g in &b.groups {
        let mut name = Some(&g.name);
        for i in &g.items {
            for k in copies.get(&i["id"].as_i64().unwrap_or(0)).into_iter().flatten() {
                // the value is written on the item: it is that of its first copy
                let (price, value) = (k["prezzo"].as_f64(), i["value"].as_f64().filter(|_| k["prima"] == 1));
                count += 1;
                paid += price.unwrap_or(0.0); worth += value.unwrap_or(0.0); sure += value.or(price).unwrap_or(0.0);
                unknown += (value.is_none() && price.is_none()) as i32;
                let code = ["isbn13", "isbn10", "ean"].iter().map(|k| str(i, k)).find(|s| !s.is_empty()).unwrap_or("");
                let made = joined([who(i), str(&i["editori"][0], "nome").into(), i["anno_pubblicazione"].as_i64().map(|y| y.to_string()).unwrap_or_default(), code.into(), str(k, "etichetta").into()], ", ");
                let state = joined([str(k, "condizione").into(), str(k, "data_acquisizione").split_at_checked(10).map(|d| w.day(d.0)).unwrap_or_default(), str(k, "posto").into()], ", ");
                let row = [title(i), state, money(price), money(value)];
                let h = (p.tall(&row[0], COLS[1] - COLS[0] - 4.0 * MM, 8.5, false) + p.tall(&made, COLS[1] - COLS[0] - 4.0 * MM, 7.0, false)).max(p.tall(&row[1], COLS[2] - COLS[1] - 18.0 * MM, 8.5, false)) + 5.0;
                if let Some(n) = name.take() { p.room(22.0 + h); p.y += 5.0; p.text(n, SIDE, WIDE, 10.0, true, false); p.y += 2.0; }
                p.room(h);
                let top = p.y;
                p.row(&[row[0].clone(), String::new(), row[2].clone(), row[3].clone()], 8.5, false, 0.0);
                p.text(&made, COLS[0], COLS[1] - COLS[0] - 4.0 * MM, 7.0, false, true);
                let left = p.y;
                p.y = top;
                p.text(&row[1], COLS[1], COLS[2] - COLS[1] - 18.0 * MM, 8.5, false, false);
                p.y = p.y.max(left) + 5.0;
            }
        }
    }
    p.top = None;
    p.room(70.0);
    p.put(Ink::Rule(p.y));
    p.y += 6.0;
    p.row(&[w.say("Copie: {n}").replace("{n}", &count.to_string()), w.say("Totale"), w.money(paid), w.money(worth)], 9.0, true, 6.0);
    p.text(&format!("{}: {}", w.say("Valore complessivo, con il prezzo dove il valore manca"), w.money(sure)), SIDE, WIDE, 11.0, true, false);
    if unknown > 0 { p.text(&w.say("Senza prezzo né valore: {n}").replace("{n}", &unknown.to_string()), SIDE, WIDE, 9.0, false, true); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(app: &App, b: Value) -> i64 { match app.handle(Req::new("POST", "/api/books", b.to_string().into_bytes())) { Reply::Json(_, v) => v["id"].as_i64().unwrap_or_else(|| panic!("{v}")), _ => panic!() } }
    fn texts(p: &Paper) -> Vec<String> { p.pages.iter().flatten().filter_map(|i| if let Ink::Text(.., t) = i { Some(t.clone()) } else { None }).collect() }
    /// Nothing is written over the edge of the paper or over the number of the page.
    fn inside(p: &Paper) {
        for i in p.pages.iter().flatten() {
            let (x, y, w, h) = match i { Ink::Text(x, y, size, bold, _, t) => (*x, y - size, p.f.width(t, *bold, *size), *size), Ink::Rule(y) => (SIDE, *y, WIDE, 0.5), Ink::Cover(x, y, w, h, _) => (*x, *y, *w, *h) };
            assert!(x >= SIDE - 0.1 && y >= SIDE - 6.0 && x + w <= W - SIDE + 0.1 && y + h <= FOOT + 1.0, "{x} {y} {w} {h}");
        }
    }

    #[test]
    fn what_is_on_the_paper() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::with(dir.path(), Box::new(crate::scrape::Recorded("tests/fixtures".into()))).unwrap();
        let lay = |q: &str| lay(&app, &Req::new("GET", &format!("/api/export/pdf?{q}"), vec![]));
        assert!(lay("").is_err_and(|e| e.status == 422));
        let rose = make(&app, json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }], "prezzo": 10.5, "value": 1200, "copie_totali": 2 }));
        make(&app, json!({ "titolo": "Àlbum", "autori": [{ "nome": "Umberto Eco" }], "prezzo": 5 }));
        make(&app, json!({ "titolo": "Senza niente" }));
        make(&app, json!({ "titolo": "Lo vorrei", "is_desiderata": 1, "value": 99999 }));
        let p = lay("cosa=inventario").unwrap();
        let t = texts(&p);
        for x in ["1.200,00", "15,50", "Copie: 4", "Valore complessivo, con il prezzo dove il valore manca: 1.205,00", "Senza prezzo né valore: 2", "Eco, Umberto", "Senza autore"] { assert!(t.iter().any(|y| y == x), "{x}: {t:?}"); }
        assert!(!t.iter().any(|x| x.contains("vorrei")));
        // one that is lost is not counted
        let k = exemplars::list(&app.db(), rose).unwrap()[1]["id"].clone();
        app.handle(Req::new("PUT", &format!("/api/exemplars/{k}"), json!({ "stato": "persa" }).to_string().into_bytes()));
        assert!(texts(&lay("cosa=inventario").unwrap()).iter().any(|x| x == "Copie: 3"));
        let t = texts(&lay("con_desiderata=1").unwrap());
        let at = |x: &str| t.iter().position(|y| y == x).unwrap_or_else(|| panic!("{x}: {t:?}"));
        assert!(at("Eco, Umberto") < at("Àlbum") && at("Àlbum") < at("Il nome della rosa") && at("Il nome della rosa") < at("Senza autore") && at("Lo vorrei (Desiderio)") > 0);
        // long titles, words that never end, many pages
        for i in 0..60 { make(&app, json!({ "titolo": format!("{i} {}", "Parole che continuano ".repeat(i % 11)), "sottotitolo": "x".repeat(250), "autori": [{ "nome": format!("Autore {}", i % 7) }], "prezzo": 999999, "value": 999999, "condition_lt": "Lunga descrizione dello stato ".repeat(6) })); }
        for q in ["", "ordine=genere", "ordine=posizione&copertine=1", "cosa=inventario", "cosa=inventario&ordine=posizione"] { let p = lay(q).unwrap(); assert!(p.pages.len() > 3 && p.pages.iter().all(|p| !p.is_empty())); inside(&p); assert!(p.finish("a.pdf".into()).is_ok()); }
        assert!(lay("ordine=altro").is_err());
    }
}
