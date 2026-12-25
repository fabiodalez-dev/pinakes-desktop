//! The library as a folder of pages, for whoever wants to show it: written on this computer and nothing more. Publishing it is
//! up to the person, on any place that holds files. Prices, loans, notes, votes and people are never in it.
use crate::{catalog, db, exchange, home, markdown, pictures, print, routes::tx, text, words::Words, App, Error, Req, Res};
use html_escape::encode_quoted_attribute as attr;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, path::Path};

pub const FOLDER: &str = "pagina_cartella";
const HOW: &str = "pagina_opzioni";
const MOST: usize = 20_000;
/// What tells a folder made here from any other, and what another library reads to search this one (friends.rs).
pub const LIST: &str = "catalogo.json";
pub const MARK: &str = "pinakes-pagina";
/// The choices that are a yes or a no, and what each is until somebody decides.
const YES: [(&str, bool); 6] = [("nascosti", false), ("copertine", true), ("descrizioni", true), ("posizioni", false), ("desideri", false), ("nascosta", true)];

fn how(c: &rusqlite::Connection) -> Res<Value> {
    let kept: Value = db::setting(c, HOW)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut o = clean(&kept);
    o["tag"] = json!(c.prepare("SELECT id FROM main.tag WHERE fuori_pagina ORDER BY id")?.query_map([], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?);
    Ok(o)
}
/// Which tags stay out is written on the tags, so that it follows them when they are joined.
fn keep(c: &rusqlite::Connection, b: &Value) -> Res<Value> {
    db::set_setting(c, HOW, &clean(b).to_string())?;
    if b["tag"].is_array() { c.execute("UPDATE main.tag SET fuori_pagina = id IN (SELECT value FROM json_each(?))", [b["tag"].to_string()])?; }
    how(c)
}
/// Whoever keeps something from a person of the house does not mean to show it to everybody.
const HIDDEN: &str = "SELECT libro_id FROM main.nascosti UNION SELECT j.libro_id FROM main.libri_tag j JOIN main.nascosti_tag n ON n.tag_id = j.tag_id";
fn clean(b: &Value) -> Value {
    let mut o: serde_json::Map<String, Value> = YES.iter().map(|(k, d)| (k.to_string(), json!(b[k].as_bool().or_else(|| b[k].as_i64().map(|n| n == 1)).unwrap_or(*d)))).collect();
    o.insert("testo".into(), json!(text::trim(b["testo"].as_str().unwrap_or("")).chars().take(2000).collect::<String>()));
    Value::Object(o)
}
/// What would go in the pages: the items, without the ones kept out one by one, by tag, or because they are only wanted.
fn chosen(c: &rusqlite::Connection, o: &Value) -> Res<Vec<Value>> {
    let out: HashSet<i64> = c.prepare(&format!("SELECT j.libro_id FROM main.libri_tag j JOIN main.tag t ON t.id = j.tag_id WHERE t.fuori_pagina{}", if o["nascosti"] == true { String::new() } else { format!(" UNION {HIDDEN}") }))?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut all = catalog::list(c, &Req::new("GET", "/api/books?sort=autore", vec![]), true)?["items"].as_array_mut().map(std::mem::take).unwrap_or_default();
    all.retain(|b| b["non_pubblicare"] != 1 && (o["desideri"] == true || b["is_desiderata"] != 1) && b["id"].as_i64().is_some_and(|i| !out.contains(&i)));
    Ok(all)
}

pub fn state(app: &App) -> Res<Value> {
    let c = app.db();
    let o = how(&c)?;
    let n = chosen(&c, &o)?.len();
    let total: i64 = c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL", [], |r| r.get(0))?;
    let alone: i64 = c.query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL AND non_pubblicare = 1", [], |r| r.get(0))?;
    let hidden: i64 = c.query_row(&format!("SELECT count(*) FROM main.libri WHERE deleted_at IS NULL AND id IN ({HIDDEN})"), [], |r| r.get(0))?;
    Ok(json!({ "nascosti": hidden, "opzioni": o, "cartella": db::setting(&c, FOLDER)?.unwrap_or_default(), "titoli": n, "totale": total, "esclusi": alone }))
}

/// Keeps the choices, so that the page can say how many titles they leave.
pub fn choose(app: &App, b: &Value) -> Res<Value> {
    tx(app, |c| keep(c, b))?;
    state(app)
}

/// The first page, when it is one made here: what the window opens.
pub fn first(app: &App) -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(db::setting(&app.db(), FOLDER).ok()??);
    serde_json::from_slice::<Value>(&std::fs::read(dir.join(LIST)).ok()?).ok().filter(|v| v["formato"] == MARK)?;
    Some(dir.join("index.html")).filter(|p| p.is_file())
}

struct Page<'a> { w: Words, name: String, o: &'a Value, kinds: HashMap<String, String>, day: String }
fn e(s: &str) -> String { attr(s).into_owned() }
fn s<'a>(b: &'a Value, k: &str) -> &'a str { b[k].as_str().unwrap_or("") }

impl Page<'_> {
    fn whole(&self, title: &str, up: &str, body: &str, js: &str) -> String {
        format!("<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta name=\"color-scheme\" content=\"light dark\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src {}; img-src 'self' file:; base-uri 'none'; form-action 'none'\">{}<meta name=\"referrer\" content=\"no-referrer\">\
<title>{}</title>\n<style>{}</style></head><body>\n{up}{body}\n<footer><p>{}</p></footer>{}</body></html>\n",
            e(&self.w.lang), if js.is_empty() { "'none'" } else { "'unsafe-inline'" }, if self.o["nascosta"] == true { "<meta name=\"robots\" content=\"noindex\">" } else { "" },
            e(title), include_str!("site.css"), e(&self.w.say("Fatta con Pinakes Desktop. Aggiornata il {d}.").replace("{d}", &self.w.day(&self.day))),
            if js.is_empty() { String::new() } else { format!("<script>{js}</script>") })
    }
    fn kind(&self, b: &Value) -> String { self.kinds.get(s(b, "tipo_media")).cloned().unwrap_or_default() }
    fn picture(&self, b: &Value, up: &str, has: &HashSet<i64>) -> String {
        if b["id"].as_i64().is_some_and(|i| has.contains(&i)) { format!("<img src=\"{up}copertine/{}.jpg\" alt=\"\" loading=\"lazy\">", b["id"]) } else { format!("<span class=\"senza\" aria-hidden=\"true\">{}</span>", e(s(b, "titolo"))) }
    }
    fn index(&self, all: &[Value], has: &HashSet<i64>) -> String {
        let pick = |id: &str, label: String, f: &dyn Fn(&Value) -> String| {
            let mut l: Vec<String> = all.iter().map(f).filter(|x| !x.is_empty()).collect::<HashSet<_>>().into_iter().collect();
            l.sort_by_cached_key(|x| text::sort_key(x, self.w.lang == "da"));
            if l.len() < 2 { return String::new(); }
            format!("<select id=\"{id}\" aria-label=\"{}\"><option value=\"\">{}</option>{}</select>", e(&label), e(&label), l.iter().map(|x| format!("<option>{}</option>", e(x))).collect::<String>())
        };
        let mut list = String::new();
        for b in all {
            let year = b["anno_pubblicazione"].as_i64().map(|y| y.to_string()).unwrap_or_default();
            list += &format!("<li data-t=\"{}\" data-g=\"{}\" data-c=\"{}\"><a href=\"schede/{}.html\">{}<b>{}</b></a><span>{}</span><small>{}{}</small></li>\n", e(&self.kind(b)), e(s(b, "genere")), e(&["isbn13", "isbn10", "ean"].map(|k| s(b, k)).join(" ").to_lowercase()), b["id"], self.picture(b, "", has),
                e(&print::title(b)), e(&print::who(b)), e(&year), if b["is_desiderata"] == 1 { format!(" <em>{}</em>", e(&self.w.say("Desiderato"))) } else { String::new() });
        }
        let intro: String = paragraphs(s(self.o, "testo"));
        let n = self.w.say("Titoli: {n}");
        let body = format!("<header><h1>{}</h1>{intro}<div id=\"cerca\" hidden><input type=\"search\" aria-label=\"{search}\" placeholder=\"{search}\" autocomplete=\"off\">{}{}</div><p role=\"status\" id=\"n\" data-n=\"{}\">{}</p></header>\n<main><ul id=\"titoli\">\n{list}</ul></main>",
            e(&self.name), pick("tipo", self.w.say("Tipo"), &|b| self.kind(b)), pick("genere", self.w.say("Genere"), &|b| s(b, "genere").into()), e(&n), e(&n.replace("{n}", &all.len().to_string())), search = e(&self.w.say("Titolo, autore o ISBN")));
        self.whole(&self.name, "", &body, include_str!("site.js"))
    }
    fn item(&self, b: &Value, has: &HashSet<i64>) -> String {
        let w = &self.w;
        let mut rows: Vec<(String, String)> = vec![];
        for (role, label) in [("traduttore", w.say("Traduttore")), ("illustratore", w.say("Illustratore")), ("curatore", w.say("Curatore")), ("sceneggiatore", w.say("Sceneggiatore")), ("disegnatore", w.say("Disegnatore"))] {
            let l: Vec<&str> = b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == role).map(|a| s(a, "nome")).collect();
            rows.push((label, l.join(", ")));
        }
        let n = |k: &str| b[k].as_i64().filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default();
        rows.push((w.say("Editore"), b["editori"].as_array().into_iter().flatten().map(|x| s(x, "nome")).collect::<Vec<_>>().join(", ")));
        rows.push((w.say("Anno"), n("anno_pubblicazione")));
        rows.push((w.say("Collana"), [s(b, "collana"), s(b, "numero_serie")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ")));
        rows.push((w.say("Genere"), s(b, "genere").into()));
        rows.push((w.say("Lingua"), s(b, "lingua").into()));
        rows.push((w.say("Pagine"), n("numero_pagine")));
        rows.push(("ISBN".into(), ["isbn13", "isbn10"].iter().map(|k| s(b, k)).find(|x| !x.is_empty()).unwrap_or("").into()));
        if self.o["posizioni"] == true { rows.push((w.say("Posizione"), s(b, "posizione").into())); }
        let rows: String = rows.into_iter().filter(|r| !r.1.is_empty()).map(|(k, v)| format!("<dt>{}</dt><dd>{}</dd>", e(&k), e(&v))).collect();
        let text = if self.o["descrizioni"] == true { paragraphs(s(b, "descrizione")) } else { String::new() };
        let body = format!("<main class=\"scheda\">{}<div><h1>{}</h1>{}<p class=\"chi\">{}</p>{}<dl>{rows}</dl>{text}</div></main>", self.picture(b, "../", has), e(s(b, "titolo")),
            if s(b, "sottotitolo").is_empty() { String::new() } else { format!("<p class=\"sotto\">{}</p>", e(s(b, "sottotitolo"))) }, e(&print::who(b)), if b["is_desiderata"] == 1 { format!("<p><em>{}</em></p>", e(&w.say("Desiderato"))) } else { String::new() });
        self.whole(&format!("{} · {}", s(b, "titolo"), self.name), &format!("<nav><a href=\"../index.html\">{}</a></nav>\n", e(&self.name)), &body, "")
    }
}
fn paragraphs(t: &str) -> String { t.split('\n').map(str::trim).filter(|l| !l.is_empty()).map(|l| format!("<p>{}</p>", e(l))).collect() }

/// Writes the pages in the folder. A folder that holds other things is left alone; in one made here, what is no longer shown goes.
pub fn write(app: &App, b: &Value) -> Res<Value> {
    let dir = text::trim(b["cartella"].as_str().unwrap_or(""));
    let of = || json!({ "field": "cartella" });
    let full = || Error::new(422, "La cartella contiene altri file: scegline una vuota.").with(of());
    if !markdown::good_folder(app, dir) { return Err(Error::new(422, "Scegli una cartella che esiste, fuori da quella dei dati.").with(of())); }
    let dir = std::fs::canonicalize(dir)?;
    let mine = Some(dir.join(LIST)).filter(|f| plain(f)).and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| v["formato"] == MARK);
    // what a system leaves in a folder by itself is not something of the person
    if !mine && std::fs::read_dir(&dir)?.flatten().any(|f| !f.file_name().to_string_lossy().starts_with('.')) { return Err(full()); }
    let o = tx(app, |c| keep(c, b))?;
    let (all, page) = {
        let c = app.db();
        let all = chosen(&c, &o)?;
        if all.is_empty() { return Err(Error::new(422, "Nessun titolo da mettere nella pagina.")); }
        if all.len() > MOST { return Err(Error::new(422, "Sono troppi titoli per una pagina.")); }
        let w = Words::of(&c)?;
        let kinds = catalog::rows(&c, "SELECT codice, nome, di_serie FROM tipi", &[])?.iter().map(|k| (s(k, "codice").to_string(), if k["di_serie"] == 1 { w.say(s(k, "nome")) } else { s(k, "nome").into() })).collect();
        let name = db::setting(&c, "nome")?.filter(|s| !s.is_empty()).unwrap_or_else(|| w.say("La mia biblioteca"));
        db::set_setting(&c, FOLDER, &dir.display().to_string())?;
        (all, Page { w, name, o: &o, kinds, day: catalog::today() })
    };
    // the mark goes first: a writing left half way can be taken up again
    if !mine { place(&dir.join(LIST), json!({ "formato": MARK }).to_string().as_bytes())?; }
    let mut done = Done::default();
    for d in ["schede", "copertine"] {
        let d = dir.join(d);
        // a link to somewhere else is not followed
        if std::fs::symlink_metadata(&d).is_ok_and(|m| !m.is_dir()) { return Err(full()); }
        std::fs::create_dir_all(d)?;
    }
    let mut has = HashSet::new();
    if o["copertine"] == true {
        for b in &all {
            let (Some(i), Some(p)) = (b["id"].as_i64(), b["copertina"].as_str().filter(|p| exchange::safe_name(p)).and_then(|p| pictures::sized(app, p, 400))) else { continue };
            done.put(&dir, &format!("copertine/{i}.jpg"), &p.0)?;
            has.insert(i);
        }
    }
    for b in &all { done.put(&dir, &format!("schede/{}.html", b["id"]), page.item(b, &has).as_bytes())?; }
    done.put(&dir, "index.html", page.index(&all, &has).as_bytes())?;
    let list: Vec<Value> = all.iter().map(|b| json!({ "id": b["id"], "titolo": print::title(b), "autori": print::who(b), "anno": b["anno_pubblicazione"], "editore": b["editori"][0]["nome"], "tipo": b["tipo_media"],
        "isbn": (["isbn13", "isbn10", "ean"].iter().map(|k| s(b, k)).find(|x| !x.is_empty())), "desiderato": b["is_desiderata"] == 1, "copertina": b["id"].as_i64().is_some_and(|i| has.contains(&i)) })).collect();
    done.put(&dir, LIST, json!({ "formato": MARK, "versione": 1, "nome": page.name, "aggiornato": page.day, "titoli": list }).to_string().as_bytes())?;
    let gone = done.sweep(&dir)?;
    Ok(json!({ "titoli": all.len(), "nuovi": done.new, "aggiornati": done.changed, "uguali": done.same, "tolti": gone, "cartella": dir.display().to_string() }))
}

/// A file of the folder itself, not a link to one elsewhere.
fn plain(f: &Path) -> bool { std::fs::symlink_metadata(f).is_ok_and(|m| m.is_file()) }
/// Written beside and then put in its place whole: a link that has that name is replaced, never followed.
fn place(to: &Path, b: &[u8]) -> Res<()> {
    use std::io::Write;
    let tmp = to.with_file_name(format!(".pinakes-{}.tmp", home::hex(&home::random::<8>()?)));
    let done = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).and_then(|mut f| f.write_all(b)).and_then(|()| std::fs::rename(&tmp, to));
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    Ok(done?)
}

#[derive(Default)]
struct Done { names: HashSet<String>, new: usize, changed: usize, same: usize }
impl Done {
    /// A file that would be the same is not touched, so that only what changed has to be sent again.
    fn put(&mut self, dir: &Path, name: &str, b: &[u8]) -> Res<()> {
        let to = dir.join(name);
        let old = plain(&to).then(|| std::fs::read(&to).ok()).flatten();
        if old.as_deref() == Some(b) { self.same += 1; } else { place(&to, b)?; if old.is_some() { self.changed += 1 } else { self.new += 1 } }
        self.names.insert(name.into());
        Ok(())
    }
    /// Only files with the names given here: a number and its ending.
    fn sweep(&self, dir: &Path) -> Res<usize> {
        let mut n = 0;
        for (d, end) in [("schede", ".html"), ("copertine", ".jpg")] {
            for f in std::fs::read_dir(dir.join(d))?.flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if name.strip_suffix(end).is_some_and(|x| x.parse::<u32>().is_ok()) && !self.names.contains(&format!("{d}/{name}")) { std::fs::remove_file(f.path())?; n += 1; }
            }
        }
        Ok(n)
    }
}
