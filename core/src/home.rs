//! The library on the phones and tablets at home. Shut until the person opens it, and then only for the local network:
//! who comes in looks at things, and changes them only from a device that was allowed to.
use crate::{archives, db, doors, App, Error, Reply, Req, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha512};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, net::{IpAddr, SocketAddr, TcpListener, TcpStream}, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, MutexGuard, OnceLock, Weak}, time::{Duration, Instant}};
use subtle::ConstantTimeEq;

pub const PORT: u16 = 8470;
const ROUNDS: u32 = 210_000;
const INVITE: Duration = Duration::from_secs(15 * 60);
const DEVICES: usize = 50;
/// Connections at the same time: in all, and from the same address.
const MOST: usize = 96;
const EACH: usize = 24;
const LINE: u64 = 8 * 1024;

type Files = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

#[derive(Default)]
pub struct Home {
    app: OnceLock<Weak<App>>,
    files: OnceLock<Files>,
    open: Mutex<Option<Door>>,
    invite: Mutex<Option<Invite>>,
    /// Wrong passwords of each address: how many, and until when it has to wait.
    wrong: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    here: Mutex<HashMap<IpAddr, usize>>,
    /// Reading a picture, or trying a password, is work: one at a time for whoever is outside, and neither waits for the other.
    busy: Mutex<()>,
    reading: Mutex<()>,
    /// To open a book is work: whoever asks from the network waits for their turn.
    pages: Mutex<()>,
}
struct Door { port: u16, shut: Arc<AtomicBool> }
struct Invite { code: String, manages: bool, until: Instant }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }
pub(crate) fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub(crate) fn random<const N: usize>() -> Res<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Error::new(500, "Errore imprevisto. I dettagli sono nel registro, nella cartella dei dati.").with(json!({ "detail": e.to_string() })))?;
    Ok(b)
}
pub(crate) fn digest(s: &str) -> String { hex(&Sha256::digest(s.as_bytes())) }
pub(crate) fn same(a: &str, b: &str) -> bool { a.as_bytes().ct_eq(b.as_bytes()).into() }
pub(crate) fn now() -> String { chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn seal(password: &str) -> Res<String> {
    let salt = hex(&random::<16>()?);
    Ok(format!("{ROUNDS}${salt}${}", stretched(password, &salt, ROUNDS)))
}
fn stretched(password: &str, salt: &str, rounds: u32) -> String {
    hex(&pbkdf2::pbkdf2_hmac_array::<Sha512, 64>(password.as_bytes(), salt.as_bytes(), rounds))
}
fn opens(password: &str, sealed: &str) -> bool {
    let p: Vec<&str> = sealed.split('$').collect();
    let [rounds, salt, want] = p[..] else { return false };
    rounds.parse().is_ok_and(|n| same(&stretched(password, salt, n), want))
}

/// An address of a house or of an office, never one of the internet.
pub fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(i) => i.is_private() || i.is_loopback() || i.is_link_local(),
        IpAddr::V6(i) => i.to_ipv4_mapped().map_or(i.is_loopback(), |i| local(i.into())),
    }
}

// ---- opening and shutting ------------------------------------------------------

/// Tells the library where the pages are, and opens it at home if it was open the last time.
pub fn attach(app: &Arc<App>, files: Files) {
    let _ = app.home.app.set(Arc::downgrade(app));
    let _ = app.home.files.set(files);
    if on(app) {
        if let Err(e) = open(app) { app.log(&format!("home network: {} {}", e.msg, e.data)); }
    }
}
pub(crate) fn on(app: &App) -> bool { get(app, "rete_accesa") == "1" }
fn get(app: &App, k: &str) -> String { db::setting(&app.db(), k).ok().flatten().unwrap_or_default() }
fn port(app: &App) -> u16 { get(app, "rete_porta").parse().unwrap_or(PORT) }

fn open(app: &App) -> Res<()> {
    let port = port(app);
    let mut door = lock(&app.home.open);
    if door.as_ref().is_some_and(|d| d.port == port) { return Ok(()); }
    let me = app.home.app.get().cloned().ok_or_else(|| Error::new(500, "Qui la rete di casa non si può accendere."))?;
    // the one just shut may still be letting go of its place
    let mut tried = 0;
    let bound = loop {
        match TcpListener::bind(("0.0.0.0", port)) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && tried < 10 => { tried += 1; std::thread::sleep(Duration::from_millis(50)); }
            r => break r,
        }
    };
    let server = bound.map_err(|e| Error::new(409, "La porta è già usata da un altro programma: scegline un'altra.").with(json!({ "field": "porta", "detail": e.to_string() })))?;
    if let Some(d) = door.take() { shut(d); }
    let flag = Arc::new(AtomicBool::new(false));
    let mine = flag.clone();
    // a thread that cannot start is an error to say, not a reason to fall
    std::thread::Builder::new().spawn(move || {
        for s in server.incoming() {
            if flag.load(Ordering::SeqCst) { return; }
            // out of handles for a moment: it must not turn round without rest
            let Ok(s) = s else { std::thread::sleep(Duration::from_millis(100)); continue };
            let Some(app) = me.upgrade() else { return };
            let Ok(from) = s.peer_addr().map(|a| a.ip()) else { continue };
            if !local(from) || !enter(&app, from) { continue; }
            let (shut, them) = (flag.clone(), app.clone());
            let started = std::thread::Builder::new().spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&s, from, port, &them, &shut)));
                leave(&them, from);
            });
            if started.is_err() { leave(&app, from); }
        }
    })?;
    *door = Some(Door { port, shut: mine });
    Ok(())
}
fn shut(d: Door) {
    d.shut.store(true, Ordering::SeqCst);
    // it is waiting for somebody: this wakes it up
    let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], d.port)), Duration::from_secs(1));
}
fn close(app: &App) {
    if let Some(d) = lock(&app.home.open).take() { shut(d); }
    *lock(&app.home.invite) = None;
}
fn enter(app: &App, ip: IpAddr) -> bool {
    let mut h = lock(&app.home.here);
    if h.values().sum::<usize>() >= MOST || h.get(&ip).is_some_and(|n| *n >= EACH) { return false; }
    *h.entry(ip).or_default() += 1;
    true
}
fn leave(app: &App, ip: IpAddr) {
    let mut h = lock(&app.home.here);
    if let Some(n) = h.get_mut(&ip) { *n -= 1; if *n == 0 { h.remove(&ip); } }
}

// ---- what the settings show and change: only from the computer of the library ----

/// The addresses of this computer at home, the one it goes out with first.
fn addresses() -> Vec<IpAddr> {
    let first = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| { s.connect("192.0.2.1:9")?; s.local_addr() }).ok().map(|a| a.ip());
    let mut all: Vec<IpAddr> = if_addrs::get_if_addrs().unwrap_or_default().iter().map(|i| i.ip()).filter(|i| matches!(i, IpAddr::V4(v) if v.is_private())).collect();
    all.sort_by_key(|i| Some(*i) != first);
    all.dedup();
    all
}
/// The same as they are written, for a program that asks where the library is.
pub(crate) fn roots(app: &App) -> Vec<String> { let port = port(app); addresses().iter().map(|i| format!("http://{i}:{port}")).collect() }
fn devices(app: &App) -> Vec<Value> { serde_json::from_str(&get(app, "rete_dispositivi")).unwrap_or_default() }
/// Reads the list and writes it back without letting go of the library, or two at the door would lose one another.
fn change<T>(app: &App, f: impl FnOnce(&mut Vec<Value>) -> Res<T>) -> Res<T> {
    let c = app.db();
    let mut l: Vec<Value> = db::setting(&c, "rete_dispositivi")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let out = f(&mut l)?;
    db::set_setting(&c, "rete_dispositivi", &json!(l).to_string())?;
    Ok(out)
}
fn status(app: &App) -> Value {
    let port = port(app);
    let seen: Vec<Value> = devices(app).into_iter().map(|mut d| { d.as_object_mut().map(|o| o.remove("chiave")); d }).collect();
    json!({ "accesa": on(app), "aperta": lock(&app.home.open).is_some(), "porta": port, "password": !get(app, "rete_password").is_empty(), "file": get(app, "rete_file") == "1",
        "indirizzi": addresses().iter().map(|i| format!("http://{i}:{port}/")).collect::<Vec<_>>(), "dispositivi": seen })
}
/// A code to be read with a phone, as the outline of its black squares.
pub(crate) fn squares(text: &str) -> Res<qrcodegen::QrCode> {
    qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).map_err(|e| Error::new(500, "Errore imprevisto. I dettagli sono nel registro, nella cartella dei dati.").with(json!({ "detail": e.to_string() })))
}
/// What goes before a code for a device at home to open it: nothing when the network is off, and the code is only a code.
pub(crate) fn link(app: &App) -> String {
    if !on(app) { return String::new(); }
    addresses().first().map(|i| format!("http://{i}:{}/#/c/", port(app))).unwrap_or_default()
}
fn qr(text: &str) -> Res<Value> {
    let q = squares(text)?;
    let n = q.size();
    let d: String = (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).filter(|(x, y)| q.get_module(*x, *y)).map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect();
    Ok(json!({ "url": text, "lato": n, "disegno": d }))
}
pub(crate) fn name(s: &str) -> String { crate::text::collapse(s).chars().filter(|c| !c.is_control()).take(60).collect() }
pub(crate) fn gone() -> Error { Error::new(404, "Elemento non trovato.") }

pub(crate) fn route(app: &App, m: &str, path: &[&str], r: &Req) -> Res<Value> {
    match (m, path) {
        ("GET", []) => {}
        ("PUT", []) => {
            let b = r.json()?;
            if let Some(p) = b["porta"].as_i64().or_else(|| b["porta"].as_str().and_then(|s| s.trim().parse().ok())) {
                if !(1024..=65535).contains(&p) { return Err(Error::new(422, "La porta va da 1024 a 65535.").with(json!({ "field": "porta" }))); }
                let old = port(app);
                db::set_setting(&app.db(), "rete_porta", &p.to_string())?;
                if on(app) && old as i64 != p {
                    // the door stays where it was if the other place is taken
                    if let Err(e) = open(app) { db::set_setting(&app.db(), "rete_porta", &old.to_string())?; return Err(e); }
                }
            } else if !b["porta"].is_null() { return Err(Error::new(422, "La porta va da 1024 a 65535.").with(json!({ "field": "porta" }))); }
            if let Some(p) = b["password"].as_str() {
                if !p.is_empty() && p.chars().count() < 8 { return Err(Error::new(422, "La password deve avere almeno 8 caratteri.").with(json!({ "field": "password" }))); }
                let kept = if p.is_empty() { String::new() } else { seal(p)? };
                db::set_setting(&app.db(), "rete_password", &kept)?;
            }
            if let Some(yes) = b["file"].as_bool() { db::set_setting(&app.db(), "rete_file", if yes { "1" } else { "" })?; }
            if let Some(yes) = b["accesa"].as_bool() {
                if yes { open(app)?; } else { close(app); }
                db::set_setting(&app.db(), "rete_accesa", if yes { "1" } else { "" })?;
            }
        }
        // a code good for one device and for a quarter of an hour
        ("POST", ["invite"]) => {
            if lock(&app.home.open).is_none() { return Err(Error::new(409, "La rete di casa è spenta.")); }
            let code = hex(&random::<16>()?);
            *lock(&app.home.invite) = Some(Invite { code: code.clone(), manages: r.json()?["gestisce"] == true, until: Instant::now() + INVITE });
            let port = port(app);
            return Ok(json!({ "minuti": INVITE.as_secs() / 60, "codici": addresses().iter().map(|i| qr(&format!("http://{i}:{port}/#/entra/{code}"))).collect::<Res<Vec<_>>>()? }));
        }
        ("DELETE", ["invite"]) => *lock(&app.home.invite) = None,
        ("PUT", ["devices", id]) => {
            let b = r.json()?;
            change(app, |l| {
                let d = l.iter_mut().find(|d| d["id"] == *id).ok_or_else(gone)?;
                if let Some(n) = b["nome"].as_str().map(name).filter(|n| !n.is_empty()) { d["nome"] = json!(n); }
                if let Some(g) = b["gestisce"].as_bool() { d["gestisce"] = json!(g); }
                Ok(())
            })?;
        }
        ("DELETE", ["devices", id]) => change(app, |l| { let n = l.len(); l.retain(|d| d["id"] != *id); if l.len() == n { Err(gone()) } else { Ok(()) } })?,
        _ => return Err(gone()),
    }
    Ok(status(app))
}

// ---- who comes in --------------------------------------------------------------

struct Guest { id: String, manages: bool }

fn known(app: &App, cookie: &str, from: IpAddr) -> Option<Guest> {
    let key = cookie.split(';').filter_map(|c| c.trim().strip_prefix("pinakes=")).find(|k| k.len() == 64)?;
    let key = digest(key);
    let d = devices(app).into_iter().find(|d| d["chiave"].as_str().is_some_and(|k| same(k, &key)))?;
    let id = d["id"].as_str()?.to_string();
    // written once a minute at most: a page asks for a hundred covers
    let t = now();
    if d["visto"].as_str().is_none_or(|v| v.get(..16) != t.get(..16)) || d["ip"] != from.to_string() {
        let _ = change(app, |l| { if let Some(d) = l.iter_mut().find(|d| d["id"] == *id) { d["visto"] = json!(t); d["ip"] = json!(from.to_string()); } Ok(()) });
    }
    Some(Guest { id, manages: d["gestisce"] == true })
}
/// What a browser says it is, in one word.
fn kind_of(agent: &str) -> &'static str {
    ["iPhone", "iPad", "Android", "Macintosh", "Windows", "Linux"].into_iter().find(|k| agent.contains(k)).map_or("Browser", |k| if k == "Macintosh" { "Mac" } else { k })
}
/// The password, or the code of an invitation: gives the key the device keeps from now on.
fn admit(app: &App, from: IpAddr, agent: &str, old: Option<Guest>, b: &Value) -> Res<String> {
    let _one = lock(&app.home.busy);
    waits(app, from)?;
    let code = b["codice"].as_str().unwrap_or("");
    let manages = if !code.is_empty() {
        let mut i = lock(&app.home.invite);
        let good = i.as_ref().filter(|i| i.until > Instant::now() && same(&i.code, code)).map(|i| i.manages);
        if good.is_some() { *i = None; }
        good
    } else {
        let sealed = get(app, "rete_password");
        // from the password one only looks: to manage, the person at the computer has to say so
        (!sealed.is_empty() && b["password"].as_str().is_some_and(|p| p.len() <= 1000 && opens(p, &sealed))).then_some(false)
    };
    let Some(manages) = manages else {
        missed(app, from);
        return Err(Error::new(403, if code.is_empty() { "Password sbagliata." } else { "Questo codice non vale più: fanne un altro dal computer della biblioteca." }));
    };
    lock(&app.home.wrong).remove(&from);
    let (key, id) = (hex(&random::<32>()?), hex(&random::<6>()?));
    let called = b["nome"].as_str().map(name).filter(|n| !n.is_empty()).unwrap_or_else(|| kind_of(agent).into());
    change(app, |l| {
        // the same device that comes in again does not become two, and does not lose what it was allowed
        let before = old.as_ref().and_then(|o| l.iter().position(|d| d["id"] == *o.id)).map(|i| l.remove(i));
        let manages = manages || before.as_ref().is_some_and(|d| d["gestisce"] == true);
        while l.len() >= DEVICES {
            // who came in with the password does not send away who was chosen to manage
            let far = (0..l.len()).filter(|i| l[*i]["gestisce"] != true).min_by_key(|i| l[*i]["visto"].as_str().unwrap_or("").to_string()).ok_or_else(|| Error::new(409, "Ci sono già troppi dispositivi: togline qualcuno dal computer della biblioteca."))?;
            l.remove(far);
        }
        l.push(json!({ "id": id, "nome": called, "gestisce": manages, "chiave": digest(&key), "creato": now(), "visto": now(), "ip": from.to_string() }));
        Ok(())
    })?;
    Ok(key)
}

fn waits(app: &App, from: IpAddr) -> Res<()> {
    if lock(&app.home.wrong).get(&from).is_some_and(|w| w.0 >= 5 && w.1 > Instant::now()) { return Err(Error::new(429, "Troppi tentativi: riprova tra qualche minuto.")); }
    Ok(())
}
fn missed(app: &App, from: IpAddr) {
    let mut all = lock(&app.home.wrong);
    all.retain(|_, w| w.1 + Duration::from_secs(3600) > Instant::now());
    let w = all.entry(from).or_insert((0, Instant::now()));
    w.0 += 1;
    w.1 = Instant::now() + Duration::from_secs(60 << w.0.saturating_sub(5).min(4));
}

/// What nobody but its owner reads: private notes, money, and who has what.
fn hush(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for k in ["private_comment", "prezzo", "value", "from_where", "tipo_acquisizione", "proprietario", "persona", "persona_id", "contatto", "contatti", "extra", "detail", "acquisition_source", "tag", "campi", "documenti", "digitali", "invii", "percorso", "segno_id", "digitale_id", "da_file",
                "note_private", "costo", "fornitore", "abbonamenti", "prestato_a", "prezzo_copertina", "acquisizione", "inventario", "reclamato_il", "reclami"] { o.remove(k); }
            if let Some(Value::Array(l)) = o.get_mut("esemplari") { for k in l { k.as_object_mut().map(|k| k.remove("nota")); } }
            o.values_mut().for_each(hush);
        }
        Value::Array(l) => l.iter_mut().for_each(hush),
        _ => {}
    }
}
/// How to reach a publisher is for who keeps the library.
fn contacts(o: &mut serde_json::Map<String, Value>) {
    for k in ["note", "indirizzo", "telefono", "email", "referente_nome", "referente_telefono", "referente_email", "codice_fiscale"] { o.remove(k); }
}
/// Light or dark, and how large the text is, each phone takes from itself.
fn settings(app: &App, g: &Guest) -> Value {
    let have = |k: &str| json!(if get(app, k).is_empty() { "" } else { "1" });
    json!({ "lingua": get(app, "lingua"), "nome": get(app, "nome"), "vista": get(app, "vista"), "copertine": get(app, "copertine"), "densita": get(app, "densita"), "accento": get(app, "accento"), "sotto_copertina": get(app, "sotto_copertina"), "giorni_prestito": get(app, "giorni_prestito"), "primi_passi": "visti", "ultimo_backup": crate::catalog::today(),
        "discogs_token": have("discogs_token"), "tmdb_key": have("tmdb_key"), "comicvine_key": have("comicvine_key"), "google_key": have("google_key"), "area": "consulta", "versione": env!("CARGO_PKG_VERSION"), "rete": if g.manages { "gestisce" } else { "guarda" } })
}

/// Whether a picture or a diary is of something who only looks may see: not of what is in the bin, of papers kept back, of a loan.
fn shown(app: &App, p: &[&str], v: &str) -> bool {
    let c = app.db();
    let one = |sql: &str, x: &str| c.query_row(sql, [x], |r| r.get::<_, i64>(0)).ok();
    let book = |id: i64| crate::catalog::get(&c, id).is_ok();
    match p {
        ["covers", id] if id.starts_with('a') => one("SELECT unita_id FROM archivio_file WHERE file = ?", v).is_some_and(|u| archives::kind("units").and_then(|k| archives::get(&c, k, u, true)).is_ok()),
        // the face of a person is for who manages the library
        ["covers", id] if id.starts_with('p') => false,
        ["covers", id] if id.starts_with('f') => one("SELECT libro_id FROM foto WHERE file = ? AND prestito_id IS NULL", v).is_some_and(book),
        ["covers", id] if id.starts_with('r') => one("SELECT id FROM autori WHERE ritratto = ?", v).is_some(),
        ["covers", id] if id.starts_with('e') => one("SELECT 1 FROM emeroteca_testate WHERE logo = ?1 UNION SELECT 1 FROM emeroteca_fascicoli WHERE copertina = ?1", v).is_some(),
        ["covers", id] | ["books", id, "diary"] => id.parse().is_ok_and(book),
        _ => true,
    }
}

/// The largest page of a book made for a phone or a tablet.
const WIDE: u32 = 1600;

/// The only door from the network to the library.
fn answer(app: &App, g: &Guest, mut r: Req) -> Reply {
    let asked = Req { method: String::new(), path: r.path.clone(), query: HashMap::new(), body: vec![] };
    let Some(p) = asked.parts() else { return Reply::Json(404, json!({ "error": gone().msg })) };
    let no = || Reply::Json(403, json!({ "error": Error::new(403, "Questo si fa solo dal computer della biblioteca.").msg }));
    // a file only passes through; everything else of it has to be opened, and that is done for one at a time
    let _turn = (r.method == "GET" && matches!(&p[..], ["digital", _, what, ..] if *what != "file" && crate::digital::GUESTS.contains(what))).then(|| lock(&app.home.pages));
    if _turn.is_some() && r.q("w").parse::<u32>().is_ok_and(|w| w > WIDE) { r.query.insert("w".into(), WIDE.to_string()); }
    match (r.method.as_str(), &p[..]) {
        ("GET", ["settings"]) => return Reply::Json(200, settings(app, g)),
        // how the pages look is a choice of who sits at the computer: a phone changes it for itself only
        ("PUT", ["settings"]) => return Reply::Json(200, settings(app, g)),
        ("POST", ["scan"]) => { let _one = lock(&app.home.reading); return app.handle(r); }
        (_, ["net" | "program" | "ereaders" | "folders" | "news" | "settings" | "services" | "backup" | "restore" | "copies" | "import" | "export" | "update", ..]) => return no(),
        // whole archives, those kept back too; and what cannot be taken back
        (_, ["archives" | "periodicals", "import" | "export", ..]) | ("DELETE", ["trash", ..]) => return no(),
        // the programs of this computer are started only from it
        // an issue of the news, which the reader opens as a file
        (_, ["digital", id, ..]) if id.starts_with('-') => return no(),
        (_, ["digital", _, "convert" | "editor", ..] | ["books", _, "send", ..]) => return no(),
        _ => {}
    }
    if g.manages {
        // a file of this computer is chosen only by who sits at it
        if p[0] == "digital" && r.method == "POST" && r.json().is_ok_and(|b| !b["percorso"].is_null()) { return no(); }
        return match app.handle(r) { Reply::Json(s, mut v) => { if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f };
    }
    // one by one, so that what is added tomorrow stays shut until somebody thinks about it
    let looks = r.method == "GET" && match &p[..] {
        ["books"] | ["loans"] | ["parts"] | ["options"] | ["authors"] | ["publishers"] | ["genres"] | ["types"] | ["collections"] | ["series", "tree"] => true,
        ["books", "near"] => true,
        ["covers", id] => *id != "remote",
        ["books" | "collections" | "authors" | "publishers" | "series" | "shelves" | "genres", id] => id.parse::<i64>().is_ok(),
        ["books", _, "diary"] | ["series", _, "inside"] | ["codes"] => true,
        ["overview"] => true,
        ["digital", id, what] | ["digital", id, what, _] => id.parse::<i64>().is_ok() && crate::digital::GUESTS.contains(what) && get(app, "rete_file") == "1",
        ["overview", what] => *what != "tag",
        ["archives", "units" | "agents" | "activities" | "places"] | ["archives", "units" | "agents" | "activities" | "places", _] => true,
        // not the subscriptions: who sells them and what they cost is for the owner
        ["periodicals"] | ["periodicals", "summary" | "issues" | "articles"] => true,
        ["periodicals", id] | ["periodicals", "issues", id] | ["periodicals", "articles", id] => id.parse::<i64>().is_ok(),
        ["periodicals", "issues" | "articles", _, "pdf"] | ["periodicals", "articles", _, "ris"] => true,
        ["archives", "files", id] => {
            let seen = || -> Res<()> { let c = app.db(); let f = archives::file(&c, id.parse().map_err(|_| gone())?)?; archives::get(&c, archives::kind("units")?, f["unita_id"].as_i64().unwrap_or(0), true).map(|_| ()) };
            if seen().is_err() { return Reply::Json(404, json!({ "error": gone().msg })); }
            true
        }
        _ => false,
    };
    if !looks || r.q("cestino") == "1" { return no(); }
    if !shown(app, &p, r.q("v")) { return Reply::Json(404, json!({ "error": gone().msg })); }
    // the names of who has a book are not shown, so they cannot be searched for either
    if p[0] == "loans" { r.query.retain(|k, _| k == "libro"); }
    // how fast somebody reads is theirs to know
    r.query.remove("ore");
    if ["archives", "books", "overview"].contains(&p[0]) { r.query.insert("pubblici".into(), "1".into()); }
    match app.handle(r) {
        // nor is it said that a card is of somebody
        Reply::Json(_, v) if p[0] == "codes" && v["tipo"] == "persona" => Reply::Json(404, json!({ "error": "Nessuna scheda ha questo codice." })),
        Reply::Json(s, mut v) => {
            // the files of a book are for the others only when its owner says so, and never where the reading got to
            let files = if p[0] == "books" && p.len() == 2 && get(app, "rete_file") == "1" { v["digitali"].take() } else { Value::Null };
            // what was highlighted in a file is somebody's reading, and words of a file that may be shut
            if let (["books", _, "diary"], Some(l)) = (&p[..], v["appunti"].as_array_mut()) { l.retain(|x| x["da_file"] == 0); }
            hush(&mut v);
            if let Value::Array(l) = files { v["digitali"] = l.iter().map(|f| json!({ "id": f["id"], "nome": f["nome"], "formato": f["formato"], "dimensione": f["dimensione"], "protetto": f["protetto"], "ascolto": f["ascolto"], "si_legge": f["si_legge"], "quando": f["quando"], "durata": f["durata"] })).collect(); }
            match &p[..] {
                ["loans"] => for x in v["items"].as_array_mut().into_iter().flatten() {
                    *x = json!({ "id": x["id"], "libro_id": x["libro_id"], "data_prestito": x["data_prestito"], "data_scadenza": x["data_scadenza"], "data_restituzione": x["data_restituzione"] });
                },
                ["publishers"] => for x in v["items"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) { contacts(x); },
                ["publishers" | "collections", _] => { v.as_object_mut().map(contacts); }
                ["books", _, "diary"] if s == 200 => {
                    v["letture"] = json!([]);
                    v["sedute"] = json!([]);
                    v.as_object_mut().map(|o| o.remove("tempo"));
                    if let Some(l) = v["appunti"].as_array_mut() { l.retain(|x| x["citazione"] == 1); }
                    if let Some(l) = v["foto"].as_array_mut() { l.retain(|x| x["prestito_id"].is_null()); }
                }
                _ => {}
            }
            if s >= 500 { v["data"] = Value::Null; }
            Reply::Json(s, v)
        }
        f => f,
    }
}

// ---- the wire ------------------------------------------------------------------

/// `disk`: a file sent from where it is, a piece at a time, instead of `bytes`.
struct Out { status: u16, mime: String, more: String, bytes: Vec<u8>, disk: Option<std::path::PathBuf> }
fn say(status: u16, v: Value) -> Out { Out { status, mime: "application/json".into(), more: "Cache-Control: no-store\r\n".into(), bytes: v.to_string().into_bytes(), disk: None } }
fn error(e: Error) -> Out { say(e.status, json!({ "error": e.msg })) }

/// A connection that has to come to an end: a byte now and then does not keep it.
struct Until<'a> { s: &'a TcpStream, end: std::cell::Cell<Instant> }
impl Until<'_> {
    fn left(&self) -> std::io::Result<Duration> {
        let d = self.end.get().saturating_duration_since(Instant::now());
        if d.is_zero() { return Err(std::io::ErrorKind::TimedOut.into()); }
        Ok(d.min(Duration::from_secs(15)))
    }
    fn more(&self, secs: u64) { self.end.set(Instant::now() + Duration::from_secs(secs)); }
}
impl Read for &Until<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.s.set_read_timeout(Some(self.left()?))?; (&mut &*self.s).read(b) }
}
impl Write for &Until<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.s.set_write_timeout(Some(self.left()?))?; (&mut &*self.s).write(b) }
    fn flush(&mut self) -> std::io::Result<()> { (&mut &*self.s).flush() }
}

fn serve(s: &TcpStream, from: IpAddr, port: u16, app: &App, shut: &AtomicBool) -> std::io::Result<()> {
    let slow = Until { s, end: std::cell::Cell::new(Instant::now() + Duration::from_secs(15)) };
    let mut r = BufReader::new(&slow);
    let mut line = || -> std::io::Result<String> { let mut l = String::new(); r.by_ref().take(LINE).read_line(&mut l)?; Ok(l) };
    let first = line()?;
    let mut w = first.split_whitespace();
    let (Some(method), Some(url)) = (w.next(), w.next()) else { return Ok(()) };
    let mut head: HashMap<String, String> = HashMap::new();
    let mut twice = false;
    for n in 0.. {
        let l = line()?;
        if l.trim().is_empty() { break; }
        if n > 80 { return Ok(()); }
        if let Some((k, v)) = l.split_once(':') { twice |= head.insert(k.to_ascii_lowercase(), v.trim().into()).is_some_and(|_| ["host", "content-length"].contains(&k.to_ascii_lowercase().as_str())); }
    }
    let h = |k: &str| head.get(k).map(String::as_str).unwrap_or("");
    let mut out = if twice || !h("transfer-encoding").is_empty() { say(400, json!({ "error": "Dati non validi." })) }
        else if shut.load(Ordering::SeqCst) { return Ok(()) }
        else if !meant(h("host"), port) { error(Error::new(403, "Indirizzo non valido.")) }
        // the e-readers, each with its key: see doors.rs. They are programs, and do not say where they come from
        else if doors::mine(url) {
            let origin = h("origin");
            let who = if !origin.is_empty() && !own(origin, h("host"), method) { Err(Error::new(403, "Indirizzo non valido.")) }
                else { waits(app, from).and_then(|()| doors::known(app, from, url, h("authorization")).map_err(|e| { if e.status == 403 { missed(app, from); return Error::new(401, &e.msg); } e })) };
            let len: u64 = h("content-length").parse().unwrap_or(0);
            match who {
                Err(e) => { if len <= 1 << 20 { std::io::copy(&mut r.by_ref().take(len), &mut std::io::sink())?; } let mut o = error(e); if o.status == 401 { o.more += "WWW-Authenticate: Basic realm=\"Pinakes\", charset=\"UTF-8\"\r\n"; } o }
                Ok(_) if len > 1 << 20 => error(Error::new(413, "Il file è troppo grande.")),
                Ok(a) => {
                    slow.more(300);
                    let mut body = vec![];
                    r.by_ref().take(len).read_to_end(&mut body)?;
                    if (body.len() as u64) < len { return Ok(()); }
                    let _turn = lock(&app.home.pages);
                    let (r, head) = doors::answer(app, &a, h("host"), h("x-kobo-synctoken"), Req::new(method, url, body));
                    let mut o = carried(r, false);
                    o.more += &head;
                    o
                }
            }
        }
        else if !own(h("origin"), h("host"), method) { error(Error::new(403, "Indirizzo non valido.")) }
        else if url.starts_with("/api/") {
            let guest = known(app, h("cookie"), from);
            let len: u64 = h("content-length").parse().unwrap_or(0);
            // a file takes its time on a weak signal, for those who are in
            slow.more(if guest.is_some() { 300 } else { 15 });
            // nobody sends much before saying who they are
            let most = match &guest { None => 4 << 10, Some(g) if g.manages => 64 << 20, Some(_) => 16 << 20 };
            if len > most {
                // what is on its way is read and dropped, or the answer would not arrive
                if len <= 64 << 20 { std::io::copy(&mut r.by_ref().take(len), &mut std::io::sink())?; }
                error(Error::new(if guest.is_none() { 401 } else { 413 }, "Il file è troppo grande."))
            } else {
                let mut body = vec![];
                r.by_ref().take(len).read_to_end(&mut body)?;
                if (body.len() as u64) < len { return Ok(()); }
                reply(app, from, h("user-agent"), guest, Req::new(method, url, body))
            }
        } else if method != "GET" { say(405, json!({ "error": "Dati non validi." })) }
        else { page(app, url) };
    slow.more(300);
    let part = match &out.disk { Some(p) => crate::digital::sent(p, h("range"), u64::MAX)?, None => crate::digital::Sent { status: out.status, head: String::new(), from: 0, len: out.bytes.len() as u64 } };
    out.more += &part.head;
    let mut w = &slow;
    write!(w, "HTTP/1.1 {} -\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n\r\n", part.status, out.mime, part.len, out.more)?;
    if let Some(p) = &out.disk {
        // a long recording lasts longer than a page: who keeps taking it keeps the line
        let mut f = std::fs::File::open(p)?;
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(part.from))?;
        let mut left = part.len;
        while left > 0 { slow.more(120); let n = std::io::copy(&mut Read::by_ref(&mut f).take(left.min(1 << 20)), &mut w)?; if n == 0 { break; } left -= n; }
    }
    w.write_all(&out.bytes)?;
    w.flush()
}
/// Called by its number: a site of the internet that gave its name to this address is sent away.
fn meant(host: &str, port: u16) -> bool {
    host.rsplit_once(':').is_some_and(|(h, p)| p == port.to_string() && (h == "localhost" || h.parse().is_ok_and(local)))
}
/// Changes are asked by these pages, never by another site open in the same browser.
fn own(origin: &str, host: &str, method: &str) -> bool {
    if origin.is_empty() { method == "GET" } else { origin.strip_prefix("http://") == Some(host) }
}

fn reply(app: &App, from: IpAddr, agent: &str, guest: Option<Guest>, r: Req) -> Out {
    if r.method == "POST" && r.path == "/api/net/enter" {
        return match r.json().and_then(|b| admit(app, from, agent, guest, &b)) {
            Ok(key) => { let mut o = say(200, json!({})); o.more += &format!("Set-Cookie: pinakes={key}; Path=/; Max-Age=34560000; HttpOnly; SameSite=Strict\r\n"); o }
            Err(e) => error(e),
        };
    }
    let Some(g) = guest else {
        // the page of the entrance speaks the language of the library
        return say(401, json!({ "error": Error::new(401, "Prima entra con la password o con il codice QR.").msg, "data": { "lingua": get(app, "lingua"), "nome": get(app, "nome"), "password": !get(app, "rete_password").is_empty() } }));
    };
    if r.method == "POST" && r.path == "/api/net/leave" {
        let _ = change(app, |l| { l.retain(|d| d["id"] != *g.id); Ok(()) });
        return say(200, json!({}));
    }
    let still = r.path.starts_with("/api/covers/") && !r.q("v").is_empty();
    carried(answer(app, &g, r), still)
}
/// An answer on its way out. `still`: it will never be another. Without a name it is a page, not a file to save.
fn carried(r: Reply, still: bool) -> Out {
    match r {
        Reply::Json(s, v) => say(s, v),
        Reply::File { name, mime, bytes } if name.is_empty() => Out { status: 200, mime, bytes, disk: None, more: "Cache-Control: no-store\r\n".into() },
        r => {
            let (name, mime, bytes, disk) = match r { Reply::File { name, mime, bytes } => (name, mime, bytes, None), Reply::Disk { name, mime, path } => (name, mime, vec![], Some(path)), Reply::Json(..) => return error(gone()) };
            let plain: String = name.chars().map(|c| if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' { c } else { '_' }).collect();
            let full: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
            Out { status: 200, mime, bytes, disk, more: format!("Content-Disposition: attachment; filename=\"{plain}\"; filename*=UTF-8''{full}\r\nCache-Control: {}\r\n", if still { "private, max-age=31536000, immutable" } else { "no-store" }) }
        }
    }
}
fn page(app: &App, url: &str) -> Out {
    let p = url.split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    let good = !p.contains("..") && p.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
    let mime = match p.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8", "js" => "text/javascript", "css" => "text/css", "json" => "application/json", "woff2" => "font/woff2", "svg" => "image/svg+xml", "png" => "image/png",
        _ => return error(gone()),
    };
    match app.home.files.get().filter(|_| good).and_then(|f| f(p)) {
        Some(bytes) => Out { status: 200, mime: mime.into(), bytes, disk: None, more: format!("Cache-Control: {}\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n", if mime == "font/woff2" { "max-age=604800" } else { "no-cache" }) },
        None => error(gone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_book_is_opened_for_one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        app.db().execute("INSERT INTO impostazioni (chiave, valore) VALUES ('rete_file', '1')", []).unwrap();
        let req = |what: &str| Req::new("GET", &format!("/api/digital/1/{what}"), vec![]);
        for manages in [false, true] {
            let g = Guest { id: String::new(), manages };
            for what in ["book", "part/0", "asset", "page/0", "words/0", "find", "chapters"] {
                let turn = lock(&app.home.pages);
                std::thread::scope(|s| {
                    let (tell, hear) = std::sync::mpsc::channel();
                    let (app, g) = (&app, &g);
                    let r = req(what);
                    s.spawn(move || { let _ = answer(app, g, r); let _ = tell.send(()); });
                    // the file only passes through, and waits for nobody
                    let _ = answer(app, g, req("file"));
                    assert!(hear.recv_timeout(Duration::from_millis(50)).is_err(), "{what} did not wait");
                    drop(turn);
                    assert!(hear.recv().is_ok());
                });
            }
        }
    }
}
