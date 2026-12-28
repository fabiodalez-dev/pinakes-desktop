//! The e-readers: those connected with a cable, which show themselves as a disk, and those a file reaches by e-mail.
use crate::{catalog::{self, rows}, db, doors, home, kobo, digital::{self, gone}, ebook, mail, program, App, Error, Req, Res};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A folder chosen by hand, and the addresses: they are of this computer and of this person.
pub const FOLDER: &str = "lettori_cartella";
pub const POST: &str = "lettori_posta";
const MOST: usize = 20;
const ANY: &[&str] = &["epub", "azw3", "mobi", "pdf", "fb2", "cbz"];

/// How to know a reader by what is on it, where its books go, and what it opens, the best first.
const KNOWN: &[(&str, &str, &str, &[&str])] = &[
    (".kobo", "Kobo", "", &["epub", "pdf", "cbz", "mobi"]),
    (".tolino", "Tolino", "Books", &["epub", "pdf"]),
    ("system/config/global.cfg", "PocketBook", "Books", &["epub", "azw3", "mobi", "pdf", "fb2", "cbz"]),
    ("documents", "Kindle", "documents", &["azw3", "mobi", "azw", "pdf"]),
];
struct Reader { id: String, name: String, dir: PathBuf, takes: Vec<&'static str> }

/// The disks somebody may have connected. Nothing on them is opened but the few names above.
fn disks() -> Vec<PathBuf> {
    let inside = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().take(64).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>();
    if let Some(p) = std::env::var_os("PINAKES_DISKS") { return inside(Path::new(&p)); }
    if cfg!(target_os = "macos") { return inside(Path::new("/Volumes")); }
    if cfg!(windows) { return ('D'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).filter(|p| p.is_dir()).collect(); }
    ["/media", "/run/media"].iter().flat_map(|p| inside(Path::new(p))).flat_map(|p| { let mut v = inside(&p); v.push(p); v }).collect()
}
fn connected(app: &App) -> Res<Vec<Reader>> {
    let mut all = vec![];
    for d in disks() {
        let Some((mark, name, to, takes)) = KNOWN.iter().find(|k| d.join(k.0).exists()) else { continue };
        // a folder called documents is on many disks: on a Kindle there is also that of its system
        if *mark == "documents" && (!d.join("system").is_dir() || d.join("Windows").exists()) { continue; }
        // a link on the disk does not lead out of it
        let Ok(root) = digital::real(&d) else { continue };
        let to = root.join(to);
        let dir = if std::fs::symlink_metadata(&to).is_ok() { digital::real(&to).ok().filter(|p| p.starts_with(&root) && p.is_dir()) } else { Some(to) };
        if let Some(dir) = dir { all.push(Reader { id: format!("cavo:{}", d.display()), name: name.to_string(), dir, takes: takes.to_vec() }); }
    }
    if let Some(p) = db::setting(&app.db(), FOLDER)?.filter(|p| !p.is_empty()).map(PathBuf::from) {
        if p.is_dir() { all.push(Reader { id: "cavo:scelta".into(), name: p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned()), dir: p, takes: ANY.to_vec() }); }
    }
    Ok(all)
}
/// The file in which a Kindle or a Kobo on the cable keeps what was highlighted on it: the number of the reader, its name, the file.
pub(crate) fn highlights(app: &App) -> Res<Vec<(String, String, PathBuf)>> {
    Ok(connected(app)?.into_iter().filter_map(|r| {
        let f = r.dir.join(match r.name.as_str() { "Kindle" => "My Clippings.txt", "Kobo" => ".kobo/KoboReader.sqlite", _ => return None });
        // a link on the disk does not lead out of it
        let f = digital::real(&f).ok().filter(|p| p.starts_with(&r.dir) && p.is_file())?;
        Some((r.id, r.name, f))
    }).collect())
}
fn addresses(c: &Connection) -> Res<Vec<Value>> { Ok(db::setting(c, POST)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()) }
/// What an address takes: Amazon converts these by itself, elsewhere the one chosen comes first.
fn by_mail(a: &Value) -> Vec<&'static str> {
    if kindle(a["indirizzo"].as_str().unwrap_or("")) { return vec!["epub", "pdf"]; }
    let first = ANY.iter().find(|k| a["formato"] == **k);
    first.into_iter().chain(ANY.iter().filter(|k| Some(*k) != first)).copied().collect()
}
fn kindle(a: &str) -> bool { a.to_lowercase().rsplit('@').next().is_some_and(|d| d == "kindle.com" || d == "free.kindle.com" || d == "kindle.cn") }

fn letterbox(c: &Connection) -> Res<mail::Account> {
    let g = |k: &str| db::setting(c, k).map(Option::unwrap_or_default);
    Ok(mail::Account { server: g("posta_server")?, port: g("posta_porta")?.parse().unwrap_or(465), user: g("posta_utente")?, password: g("posta_password")?, from: g("posta_mittente")? })
}
fn state(app: &App) -> Res<Value> {
    let (near, home_on, home_at) = (connected(app)?, home::on(app), home::roots(app));
    let c = app.db();
    let b = letterbox(&c)?;
    Ok(json!({ "cavo": near.iter().map(|r| json!({ "id": r.id, "nome": r.name, "percorso": r.dir, "libero": fs4::available_space(r.dir.parent().filter(|_| !r.dir.exists()).unwrap_or(&r.dir)).ok(), "formati": r.takes, "su_pinakes": r.name == "Kobo" && kobo::set_here(&r.dir) })).collect::<Vec<_>>(),
        "rete": home_on, "indirizzi": home_at, "accessi": doors::list(&c)?, "cartella": db::setting(&c, FOLDER)?, "posta": addresses(&c)?, "server": { "server": b.server, "porta": b.port, "utente": b.user, "mittente": b.from, "password": !b.password.is_empty() } }))
}

/// Which file of an item goes to a reader that takes these: one it has, or one that Calibre can make.
fn which(files: &[Value], takes: &[&str], calibre: bool) -> (Option<Value>, Option<&'static str>) {
    let good = |f: &&Value| f["manca"] != true && f["da_confermare"] != true && f["ascolto"] != true;
    if let Some(f) = takes.iter().find_map(|k| files.iter().filter(good).find(|f| f["formato"] == **k)) { return (Some(f.clone()), None); }
    let to = takes.iter().find_map(|k| program::INTO.iter().find(|i| *i == k)).filter(|_| calibre);
    match (files.iter().filter(good).find(|f| f["protetto"] != true && f["protetto"] != 1), to) { (Some(f), Some(k)) => (Some(f.clone()), Some(k)), _ => (None, None) }
}
fn ways(app: &App, book: i64) -> Res<Value> {
    let (near, calibre) = (connected(app)?, program::found(app)?.is_some());
    let c = app.db();
    let files = digital::of(&c, book)?;
    let one = |id: &Value, name: &Value, way: &str, takes: &[&str]| { let (f, to) = which(&files, takes, calibre); json!({ "id": id, "nome": name, "modo": way, "formati": takes, "file": f.map(|f| json!({ "id": f["id"], "nome": f["nome"], "formato": f["formato"], "protetto": f["protetto"] })), "converti": to }) };
    let ready = !letterbox(&c)?.server.is_empty();
    let mut all: Vec<Value> = near.iter().map(|r| one(&json!(r.id), &json!(r.name), "cavo", &r.takes)).collect();
    if ready { all.extend(addresses(&c)?.iter().map(|a| one(&json!(format!("posta:{}", a["id"].as_str().unwrap_or(""))), &a["nome"], "posta", &by_mail(a)))); }
    Ok(json!({ "lettori": all, "posta_pronta": ready }))
}

fn absent() -> Error { Error::new(409, "Il lettore non è collegato.") }
fn found(app: &App, to: &str) -> Res<(Option<Reader>, Option<Value>)> {
    let near = connected(app)?.into_iter().find(|r| r.id == to);
    let far = match to.strip_prefix("posta:") { Some(id) => addresses(&app.db())?.into_iter().find(|a| a["id"] == id), None => None };
    if near.is_none() && far.is_none() { Err(absent()) } else { Ok((near, far)) }
}
/// Who opens a file of this kind as it is.
pub fn takers(app: &App, kind: &str) -> Res<Value> {
    let near = connected(app)?;
    let c = app.db();
    let ready = !letterbox(&c)?.server.is_empty();
    let mut all: Vec<Value> = near.iter().filter(|r| r.takes.contains(&kind)).map(|r| json!({ "id": r.id, "nome": r.name, "modo": "cavo" })).collect();
    if ready { all.extend(addresses(&c)?.iter().map(|a| json!({ "id": format!("posta:{}", a["id"].as_str().unwrap_or("")), "nome": a["nome"], "modo": "posta" }))); }
    Ok(json!({ "lettori": all, "posta_pronta": ready }))
}
/// Brings a file to a reader, and says its name. `who`: what follows the title in the name of the file.
pub fn hand(app: &App, to: &str, from: &Path, kind: &str, title: &str, who: &str) -> Res<String> {
    let (near, far) = found(app, to)?;
    if near.as_ref().is_some_and(|r| !r.takes.contains(&kind)) { return Err(Error::new(422, "Nessun file dell’elemento è in un formato adatto a questo lettore.")); }
    let stem: String = crate::markdown::safe(&format!("{title}{who}")).chars().take(100).collect();
    let name = format!("{}.{kind}", stem.trim());
    Ok(if let Some(r) = near {
        // the disk may have gone since it was looked at: a folder is made only on one that is there
        if !r.dir.is_dir() && !r.dir.parent().is_some_and(Path::is_dir) { return Err(absent()); }
        std::fs::create_dir_all(&r.dir)?;
        carry(from, &r.dir, &name)?;
        r.name
    } else {
        let (a, bx) = (far.unwrap_or_default(), letterbox(&app.db())?);
        if bx.server.is_empty() { return Err(Error::new(409, "Imposta prima il server della posta.")); }
        mail::send(&bx, &mail::Letter { to: a["indirizzo"].as_str().unwrap_or(""), subject: title, name: &name, mime: ebook::mime(kind), file: from })?;
        a["nome"].as_str().unwrap_or("").into()
    })
}
fn send(app: &App, book: i64, to: &str) -> Res<Value> {
    let b = catalog::get(&app.db(), book)?;
    let files = digital::of(&app.db(), book)?;
    let (near, far) = found(app, to)?;
    let takes = near.as_ref().map_or_else(|| far.as_ref().map(by_mail).unwrap_or_default(), |r| r.takes.clone());
    let (Some(f), into) = which(&files, &takes, program::found(app)?.is_some()) else { return Err(Error::new(422, "Nessun file dell’elemento è in un formato adatto a questo lettore.")) };
    let id = f["id"].as_i64().unwrap_or(0);
    let f = match into { Some(k) => program::convert(app, id, k)?["id"].as_i64().unwrap_or(0), None => id };
    let f = digital::one(&app.db(), f)?;
    let (from, kind) = (digital::there(app, &f)?, f["formato"].as_str().unwrap_or(""));
    let who = b["autori"].as_array().into_iter().flatten().find(|a| a["ruolo"] == "principale").and_then(|a| a["nome"].as_str()).map(|a| format!(" - {a}")).unwrap_or_default();
    let reader = hand(app, to, &from, kind, b["titolo"].as_str().unwrap_or(""), &who)?;
    let c = app.db();
    c.execute("INSERT INTO main.invii (libro_id, lettore, modo, formato) VALUES (?, ?, ?, ?)", params![book, reader, if to.starts_with("posta:") { "posta" } else { "cavo" }, kind])?;
    // the last ones are enough to know where a book is
    c.execute("DELETE FROM main.invii WHERE libro_id = ?1 AND id NOT IN (SELECT id FROM invii WHERE libro_id = ?1 ORDER BY id DESC LIMIT 50)", [book])?;
    Ok(json!({ "invii": of(&c, book)?, "lettore": reader, "formato": kind }))
}
/// Writes a copy on the reader. One that is already there is not written again, and another by the same name is never covered.
fn carry(from: &Path, dir: &Path, name: &str) -> Res<()> {
    let (print, size) = digital::print_of(from)?;
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
    let to = (1..100).map(|n| dir.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}).{end}") })).find(|p| std::fs::symlink_metadata(p).is_err() || p.is_file() && digital::print_of(p).is_ok_and(|x| x.0 == print)).ok_or_else(gone)?;
    if to.exists() { return Err(Error::new(409, "Il file è già sul lettore.")); }
    digital::room(dir, size)?;
    let part = dir.join(format!(".pinakes-{print}.parte"));
    let done = (|| {
        let mut out = crate::anew(&part)?;
        std::io::copy(&mut std::fs::File::open(from)?, &mut out)?;
        // it is all on the reader before anybody is told to pull the cable
        out.sync_all()?;
        std::fs::rename(&part, &to)
    })();
    if done.is_err() { let _ = std::fs::remove_file(&part); }
    done.map_err(|e| Error::new(507, "Copia sul lettore non riuscita: verifica che sia collegato e che ci sia spazio.").with(json!({ "detail": e.to_string() })))
}
/// Where the files of an item were sent, the last first.
pub fn of(c: &Connection, book: i64) -> Res<Vec<Value>> { rows(c, "SELECT id, lettore, modo, formato, quando FROM invii WHERE libro_id = ? ORDER BY id DESC", &[rusqlite::types::Value::Integer(book)]) }

fn word<'a>(b: &'a Value, k: &str) -> &'a str { b[k].as_str().unwrap_or("").trim() }
pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Value> {
    let num = |s: &str| s.parse::<i64>().map_err(|_| gone());
    let bad = |m: &str, f: &str| Err(Error::new(422, m).with(json!({ "field": f })));
    match (m, p) {
        ("GET", ["ereaders"]) => {}
        ("PUT", ["ereaders", "folder"]) => {
            let b = r.json()?;
            let d = word(&b, "cartella");
            if !d.is_empty() && !crate::markdown::good_folder(app, d) { return bad("Scegli una cartella che esiste, fuori da quella dei dati.", "cartella"); }
            db::set_setting(&app.db(), FOLDER, d)?;
        }
        ("POST", ["ereaders", "mail"]) => {
            let b = r.json()?;
            let (a, k, n) = (word(&b, "indirizzo"), word(&b, "formato"), crate::text::collapse(word(&b, "nome")));
            if !mail::address(a) { return bad("Scrivi un indirizzo di posta valido.", "indirizzo"); }
            if !ANY.contains(&k) { return bad("Formato non valido.", "formato"); }
            let c = app.db();
            let mut l = addresses(&c)?;
            if l.len() >= MOST { return Err(Error::new(409, "Numero massimo di lettori raggiunto.")); }
            if l.iter().any(|x| x["indirizzo"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(a))) { return bad("Questo indirizzo è già nell’elenco.", "indirizzo"); }
            let id = l.iter().filter_map(|x| x["id"].as_str()?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
            l.push(json!({ "id": id.to_string(), "nome": if n.is_empty() { a.to_string() } else { n.chars().filter(|c| !c.is_control()).take(60).collect() }, "indirizzo": a, "formato": k }));
            db::set_setting(&c, POST, &json!(l).to_string())?;
        }
        ("DELETE", ["ereaders", "mail", id]) => { let c = app.db(); let mut l = addresses(&c)?; l.retain(|x| x["id"] != *id); db::set_setting(&c, POST, &json!(l).to_string())?; }
        // the key is told here and never again
        ("POST", ["ereaders", "access"]) => { let key = doors::add(app, &r.json()?)?; let mut v = state(app)?; v["da_scrivere"] = json!(kobo::addresses(app, &key)); v["chiave"] = json!(key); return Ok(v); }
        ("PUT", ["ereaders", "access", id]) => doors::change(app, id, &r.json()?)?,
        // the line in the settings of a Kobo on the cable: to this library with a key, back to the shop without
        ("POST", ["ereaders", "kobo"]) => {
            let b = r.json()?;
            let k = connected(app)?.into_iter().find(|x| x.name == "Kobo" && x.id == word(&b, "lettore") && x.id != "cavo:scelta").ok_or_else(|| Error::new(409, "Il lettore non è collegato."))?;
            let to = word(&b, "indirizzo");
            let key = to.rsplit('/').next().unwrap_or("");
            let mine = doors::whole(app, key)? && kobo::addresses(app, key).iter().any(|a| a == to);
            if !to.is_empty() && !mine { return bad("Indirizzo non valido.", "indirizzo"); }
            kobo::set(&k.dir, Some(to).filter(|t| !t.is_empty()))?;
        }
        ("DELETE", ["ereaders", "access", id]) => doors::drop(app, id)?,
        ("PUT", ["ereaders", "server"]) => {
            let b = r.json()?;
            let (s, f, u) = (word(&b, "server"), word(&b, "mittente"), word(&b, "utente"));
            let port = b["porta"].as_u64().or_else(|| word(&b, "porta").parse().ok()).unwrap_or(465);
            if !s.is_empty() {
                if !mail::host(s) { return bad("Scrivi il nome del server, per esempio smtp.example.com.", "server"); }
                if !mail::address(f) { return bad("Scrivi un indirizzo di posta valido.", "mittente"); }
                if !(1..=65535).contains(&port) { return bad("La porta non è valida.", "porta"); }
                if u.chars().any(char::is_control) { return bad("Il nome utente non è valido.", "utente"); }
            }
            let c = app.db();
            let old = letterbox(&c)?;
            // a password kept for one server is never handed to another
            let kept = b["password"].as_str().filter(|p| !p.is_empty()).map(String::from).or_else(|| (old.server == s && old.user == u).then_some(old.password)).unwrap_or_default();
            // without a server nothing else of it stays
            for (k, v) in [("posta_server", s), ("posta_porta", &port.to_string()), ("posta_utente", u), ("posta_mittente", f), ("posta_password", &kept)] { db::set_setting(&c, k, if s.is_empty() { "" } else { v })?; }
        }
        ("POST", ["ereaders", "server", "test"]) => { let b = letterbox(&app.db())?; if b.server.is_empty() { return Err(Error::new(409, "Imposta prima il server della posta.")); } mail::test(&b)?; }
        ("GET", ["books", id, "send"]) => return ways(app, num(id)?),
        ("POST", ["books", id, "send"]) => return send(app, num(id)?, r.json()?["a"].as_str().unwrap_or("")),
        ("DELETE", ["books", id, "send", n]) => { let c = app.db(); c.execute("DELETE FROM main.invii WHERE id = ? AND libro_id = ?", params![num(n)?, num(id)?])?; return Ok(json!({})); }
        _ => return Err(gone()),
    }
    state(app)
}
