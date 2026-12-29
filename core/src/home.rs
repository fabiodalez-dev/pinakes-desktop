//! The library on the phones and tablets at home. Shut until the person opens it, and then only for the local network:
//! who comes in looks at things, and changes them only from a device that was allowed to.
use crate::{api, archives, borrow, db, doors, readers::{self, Who}, App, Error, Reply, Req, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha512};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, net::{IpAddr, TcpListener, TcpStream}, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, MutexGuard, OnceLock, Weak}, time::{Duration, Instant}};
use subtle::ConstantTimeEq;

pub const PORT: u16 = 8470;
const ROUNDS: u32 = 210_000;
const INVITE: Duration = Duration::from_secs(15 * 60);
/// An invitation sent to somebody by message waits for them a day.
const SENT: Duration = Duration::from_secs(24 * 3600);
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
    /// One for a device, and one for each person of the house: each opens once.
    invites: Mutex<Vec<Invite>>,
    /// Wrong passwords of each address: how many, and until when it has to wait.
    wrong: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    here: Mutex<HashMap<IpAddr, usize>>,
    /// Reading a picture, or trying a password, is work: one at a time for whoever is outside, and neither waits for the other.
    busy: Mutex<()>,
    reading: Mutex<()>,
    /// To open a book is work: whoever asks from the network waits for their turn.
    pages: Mutex<()>,
}
/// `wide`: for the whole house. Otherwise only the programs of this computer reach it, and only with a key (api.rs).
struct Door { port: u16, wide: bool, shut: Arc<AtomicBool>, there: std::thread::JoinHandle<()> }
struct Invite { code: String, manages: bool, reader: Option<String>, until: Instant }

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

/// A password as it is kept: stretched with a salt of its own, so that the file of the library does not hold it.
/// The lock of the window keeps its own the same way (lock.rs).
pub(crate) fn seal(password: &str) -> Res<String> {
    let salt = hex(&random::<16>()?);
    Ok(format!("{ROUNDS}${salt}${}", stretched(password, &salt, ROUNDS)))
}
fn stretched(password: &str, salt: &str, rounds: u32) -> String {
    hex(&pbkdf2::pbkdf2_hmac_array::<Sha512, 64>(password.as_bytes(), salt.as_bytes(), rounds))
}
pub(crate) fn opens(password: &str, sealed: &str) -> bool {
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
    if on(app) || api::on(app) {
        if let Err(e) = open(app, on(app)) { app.log(&format!("home network: {} {}", e.msg, e.data)); }
    }
}
pub(crate) fn is_open(app: &App) -> bool { lock(&app.home.open).as_ref().is_some_and(|d| d.wide) }
/// Opens, narrows or shuts the door, as the settings now say.
pub(crate) fn settle(app: &App) -> Res<()> {
    if on(app) || api::on(app) { return open(app, on(app)); }
    close(app);
    Ok(())
}
/// The address of this library for a program: at home the one the other devices use too.
pub(crate) fn place(app: &App) -> String { format!("http://{}:{}/", addresses().first().filter(|_| is_open(app)).map_or("127.0.0.1".into(), |i| i.to_string()), port(app)) }
pub(crate) fn on(app: &App) -> bool { get(app, "rete_accesa") == "1" }
fn get(app: &App, k: &str) -> String { db::setting(&app.db(), k).ok().flatten().unwrap_or_default() }
fn port(app: &App) -> u16 { get(app, "rete_porta").parse().unwrap_or(PORT) }

fn open(app: &App, wide: bool) -> Res<()> {
    let port = port(app);
    let mut door = lock(&app.home.open);
    if door.as_ref().is_some_and(|d| d.port == port && d.wide == wide) { return Ok(()); }
    let me = app.home.app.get().cloned().ok_or_else(|| Error::new(500, "Qui la rete di casa non si può accendere."))?;
    // the same place cannot be held twice: the one there is goes first
    if door.as_ref().is_some_and(|d| d.port == port) { if let Some(d) = door.take() { shut(d); } }
    // the one just shut may still be letting go of its place
    let mut tried = 0;
    let bound = loop {
        match TcpListener::bind((if wide { "0.0.0.0" } else { "127.0.0.1" }, port)) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && tried < 10 => { tried += 1; std::thread::sleep(Duration::from_millis(50)); }
            r => break r,
        }
    };
    let server = bound.map_err(|e| Error::new(409, "La porta è già usata da un altro programma: scegline un'altra.").with(json!({ "field": "porta", "detail": e.to_string() })))?;
    server.set_nonblocking(true)?;
    if let Some(d) = door.take() { shut(d); }
    let flag = Arc::new(AtomicBool::new(false));
    let mine = flag.clone();
    // a thread that cannot start is an error to say, not a reason to fall
    let there = std::thread::Builder::new().spawn(move || {
        // it looks up by itself instead of waiting to be called: whoever shuts it need not reach it, which a firewall, or
        // another program standing in front on this computer, may not allow. Right after somebody it looks up more often
        let mut last = Instant::now();
        loop {
            if flag.load(Ordering::SeqCst) || me.strong_count() == 0 { return; }
            let s = match server.accept() {
                Ok((s, _)) => s,
                Err(e) => { std::thread::sleep(Duration::from_millis(if e.kind() == std::io::ErrorKind::WouldBlock && last.elapsed() < Duration::from_secs(5) { 3 } else { 50 })); continue }
            };
            last = Instant::now();
            // on some systems it takes after the door, and would not wait for what is on its way
            if s.set_nonblocking(false).is_err() { continue; }
            let Some(app) = me.upgrade() else { return };
            let Ok(from) = s.peer_addr().map(|a| a.ip()) else { continue };
            if !local(from) || !enter(&app, from) { continue; }
            let (shut, them) = (flag.clone(), app.clone());
            let started = std::thread::Builder::new().spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&s, from, (port, wide), &them, &shut)));
                leave(&them, from);
            });
            if started.is_err() { leave(&app, from); }
        }
    })?;
    *door = Some(Door { port, wide, shut: mine, there });
    Ok(())
}
/// Comes back when the place is free: the one at the door looks up within a moment.
fn shut(d: Door) { d.shut.store(true, Ordering::SeqCst); let _ = d.there.join(); }
fn close(app: &App) {
    if let Some(d) = lock(&app.home.open).take() { shut(d); }
    lock(&app.home.invites).clear();
}
/// A person who is no longer of the house: their devices, their e-readers and their invitations go with them.
pub(crate) fn forget(app: &App, code: &str) -> Res<()> {
    lock(&app.home.invites).retain(|i| i.reader.as_deref() != Some(code));
    change(app, |l| { l.retain(|d| d["lettore"] != code); Ok(()) })?;
    doors::without(&app.db(), code)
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
    let people = readers::list(&app.db()).unwrap_or_default();
    let seen: Vec<Value> = devices(app).into_iter().map(|mut d| {
        let p = people.iter().find(|p| p["codice"] == d["lettore"]);
        d["persona"] = p.map_or(Value::Null, |p| p["nome"].clone());
        if let Some(p) = p { d["livello"] = p["livello"].clone(); }
        d.as_object_mut().map(|o| { o.remove("chiave"); o.remove("lettore") });
        d
    }).collect();
    json!({ "accesa": on(app), "aperta": is_open(app), "porta": port, "password": !get(app, "rete_password").is_empty(), "file": get(app, "rete_file") == "1",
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
/// A page of this computer as every address of it, each to be read with a phone.
pub(crate) fn codes(app: &App, page: &str) -> Res<Vec<Value>> { let port = port(app); addresses().iter().map(|i| qr(&format!("http://{i}:{port}/{page}"))).collect() }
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
                if (on(app) || api::on(app)) && old as i64 != p {
                    // the door stays where it was if the other place is taken
                    if let Err(e) = open(app, on(app)) { db::set_setting(&app.db(), "rete_porta", &old.to_string())?; return Err(e); }
                }
            } else if !b["porta"].is_null() { return Err(Error::new(422, "La porta va da 1024 a 65535.").with(json!({ "field": "porta" }))); }
            if let Some(p) = b["password"].as_str() {
                if !p.is_empty() && p.chars().count() < 8 { return Err(Error::new(422, "La password deve avere almeno 8 caratteri.").with(json!({ "field": "password" }))); }
                let kept = if p.is_empty() { String::new() } else { seal(p)? };
                db::set_setting(&app.db(), "rete_password", &kept)?;
            }
            if let Some(yes) = b["file"].as_bool() { db::set_setting(&app.db(), "rete_file", if yes { "1" } else { "" })?; }
            if let Some(yes) = b["accesa"].as_bool() {
                if yes { open(app, true)?; db::set_setting(&app.db(), "rete_accesa", "1")?; } else {
                    // off is written before anything that can fail, and the wide door is shut before the narrow one is tried
                    let kept = db::set_setting(&app.db(), "rete_accesa", "");
                    close(app);
                    kept?;
                    if api::on(app) { open(app, false)?; }
                }
            }
        }
        // a code good for one device: for a quarter of an hour, or a day when it goes to somebody by message
        ("POST", ["invite"]) => {
            if !is_open(app) { return Err(Error::new(409, "La rete di casa è spenta.")); }
            let code = hex(&random::<16>()?);
            let b = r.json()?;
            let person = b["lettore"].as_i64().map(|i| readers::get(&app.db(), i)).transpose()?;
            let reader = person.as_ref().and_then(|p| p["codice"].as_str()).map(String::from);
            let lasts = if b["giorno"] == true && reader.is_some() { SENT } else { INVITE };
            {
                let mut all = lock(&app.home.invites);
                all.retain(|i| i.reader != reader && i.until > Instant::now());
                all.push(Invite { code: code.clone(), manages: reader.is_none() && b["gestisce"] == true, reader, until: Instant::now() + lasts });
            }
            return Ok(json!({ "minuti": lasts.as_secs() / 60, "codici": codes(app, &format!("#/entra/{code}"))? }));
        }
        // the ones sent to a person stay good until they are used, or until they end
        ("DELETE", ["invite"]) => lock(&app.home.invites).retain(|i| i.reader.is_some()),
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

/// A device, and the person it is of when somebody was invited by name: then what they may do is the person's.
struct Guest { id: String, manages: bool, reader: Option<Value> }
impl Guest {
    fn who(&self) -> Who { self.reader.as_ref().and_then(|r| r["id"].as_i64()).map_or(readers::FAR, |id| Who { id, limited: !self.manages, away: true }) }
    fn lends(&self) -> bool { self.reader.as_ref().is_some_and(|r| r["livello"] == "presta") }
}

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
    let reader = match d["lettore"].as_str() {
        // of somebody this library does not know: nobody comes in, rather than somebody else
        Some(k) => Some(readers::coded(&app.db(), k).ok()??),
        None => None,
    };
    Some(Guest { id, manages: reader.as_ref().map_or(d["gestisce"] == true, |r| r["livello"] == "gestisce"), reader })
}
/// What a browser says it is, in one word.
fn kind_of(agent: &str) -> &'static str {
    ["iPhone", "iPad", "Android", "Macintosh", "Windows", "Linux"].into_iter().find(|k| agent.contains(k)).map_or("Browser", |k| if k == "Macintosh" { "Mac" } else { k })
}
/// The wrong attempts are counted by where they come from, and after five there is a wait that grows: a minute, two,
/// up to sixteen. The lock of the window counts its own here too, under an address no device has (lock.rs).
pub(crate) fn waits(app: &App, from: IpAddr) -> Res<()> {
    if wait(app, from) > 0 { return Err(Error::new(429, "Troppi tentativi: riprova tra qualche minuto.")); }
    Ok(())
}
/// The seconds still to wait, for who shows them.
pub(crate) fn wait(app: &App, from: IpAddr) -> u64 {
    lock(&app.home.wrong).get(&from).filter(|w| w.0 >= 5).map_or(0, |w| w.1.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64)
}
/// For the tests: the wait after these attempts is over.
#[cfg(test)]
pub(crate) fn rewind(app: &App, from: IpAddr) { if let Some(w) = lock(&app.home.wrong).get_mut(&from) { w.1 = Instant::now(); } }
/// The right word forgets the wrong ones.
pub(crate) fn right(app: &App, from: IpAddr) { lock(&app.home.wrong).remove(&from); }
pub(crate) fn missed(app: &App, from: IpAddr) {
    let mut all = lock(&app.home.wrong);
    all.retain(|_, w| w.1 + Duration::from_secs(3600) > Instant::now());
    let w = all.entry(from).or_insert((0, Instant::now()));
    w.0 += 1;
    w.1 = Instant::now() + Duration::from_secs(60 << w.0.saturating_sub(5).min(4));
}
/// Who borrows comes in with their link, and finds only what is of it: see borrow.rs. The code goes in a cookie
/// that is sent to those addresses alone, so that it is in no address and in no log.
fn borrower(app: &App, from: IpAddr, cookie: &str, r: Req) -> Out {
    let enter = r.method == "POST" && r.path == "/api/borrower/enter";
    let code = if enter { r.json().ok().and_then(|b| b["codice"].as_str().map(String::from)) } else { cookie.split(';').find_map(|c| c.trim().strip_prefix("prestito=")).map(String::from) };
    if let Err(e) = waits(app, from) { return error(e); }
    let Some(k) = code.as_deref().and_then(|c| borrow::known(app, c)) else {
        if code.is_some() { missed(app, from); }
        return say(401, json!({ "error": "Il collegamento non è più valido.", "data": { "lingua": get(app, "lingua"), "nome": get(app, "nome") } }));
    };
    if enter {
        let mut o = say(200, json!({}));
        o.more += &format!("Set-Cookie: prestito={}; Path=/api/borrower; Max-Age=34560000; HttpOnly; SameSite=Strict\r\n", code.unwrap_or_default());
        return o;
    }
    let mut o = carried(borrow::door(app, &k, r), false);
    if o.mime.starts_with("image/") { o.more = "Cache-Control: private, max-age=3600\r\n".into(); }
    o
}
/// The password, or the code of an invitation: gives the key the device keeps from now on.
fn admit(app: &App, from: IpAddr, agent: &str, old: Option<Guest>, b: &Value) -> Res<String> {
    let _one = lock(&app.home.busy);
    waits(app, from)?;
    let code = b["codice"].as_str().unwrap_or("");
    let good = if !code.is_empty() {
        let mut all = lock(&app.home.invites);
        all.iter().position(|i| i.until > Instant::now() && same(&i.code, code)).map(|n| all.remove(n)).map(|i| (i.manages, i.reader))
    } else {
        let sealed = get(app, "rete_password");
        // from the password one only looks: to manage, the person at the computer has to say so
        (!sealed.is_empty() && b["password"].as_str().is_some_and(|p| p.len() <= 1000 && opens(p, &sealed))).then_some((false, None))
    };
    let Some((manages, reader)) = good else {
        missed(app, from);
        return Err(Error::new(403, if code.is_empty() { "Password sbagliata." } else { "Questo codice non vale più: fanne un altro dal computer della biblioteca." }));
    };
    right(app, from);
    let (key, id) = (hex(&random::<32>()?), hex(&random::<6>()?));
    let called = b["nome"].as_str().map(name).filter(|n| !n.is_empty()).unwrap_or_else(|| kind_of(agent).into());
    change(app, |l| {
        // the same device that comes in again does not become two, and does not lose what it was allowed
        let before = old.as_ref().and_then(|o| l.iter().position(|d| d["id"] == *o.id)).map(|i| l.remove(i));
        let reader = reader.or_else(|| before.as_ref().and_then(|d| d["lettore"].as_str().map(String::from)));
        let manages = reader.is_none() && (manages || before.as_ref().is_some_and(|d| d["gestisce"] == true));
        while l.len() >= DEVICES {
            // who came in with the password does not send away who was chosen to manage
            let far = (0..l.len()).filter(|i| l[*i]["gestisce"] != true).min_by_key(|i| l[*i]["visto"].as_str().unwrap_or("").to_string()).ok_or_else(|| Error::new(409, "Ci sono già troppi dispositivi: togline qualcuno dal computer della biblioteca."))?;
            l.remove(far);
        }
        let mut d = json!({ "id": id, "nome": called, "gestisce": manages, "chiave": digest(&key), "creato": now(), "visto": now(), "ip": from.to_string() });
        if let Some(r) = reader { d["lettore"] = json!(r); }
        l.push(d);
        Ok(())
    })?;
    Ok(key)
}

/// What nobody but its owner reads: private notes, money, and who has what. `mine`: the private note is of who asks.
fn hush(v: &mut Value, mine: bool) {
    match v {
        Value::Object(o) => {
            // how far somebody got, and when they finished, is theirs: that a book was read is said, as its votes are
            if !mine { for k in ["private_comment", "date_started", "date_read", "pagina_corrente", "avanzamento_in"] { o.remove(k); } }
            for k in ["prezzo", "value", "from_where", "tipo_acquisizione", "proprietario", "persona", "persona_id", "contatto", "contatti", "extra", "detail", "acquisition_source", "tag", "campi", "documenti", "digitali", "invii", "percorso", "segno_id", "digitale_id", "da_file", "origine", "non_pubblicare",
                "note_private", "costo", "fornitore", "abbonamenti", "prestato_a", "prezzo_copertina", "acquisizione", "inventario", "reclamato_il", "reclami",
                // how a dynamic collection chooses its items, how wide a shelf is, and when what stands on it was last checked and what was missing
                "regole", "rotte", "larghezza_cm", "riscontro_il", "riscontro_esito",
                // to whom something went when it left, and what was written of an order
                "a_chi", "nota_ordine"] { o.remove(k); }
            if let Some(Value::Array(l)) = o.get_mut("esemplari") { for k in l { k.as_object_mut().map(|k| k.remove("nota")); } }
            o.values_mut().for_each(|v| hush(v, mine));
        }
        Value::Array(l) => l.iter_mut().for_each(|v| hush(v, mine)),
        _ => {}
    }
}
fn strip(v: &mut Value, k: &str) {
    match v {
        Value::Object(o) => { o.remove(k); o.values_mut().for_each(|v| strip(v, k)); }
        Value::Array(l) => l.iter_mut().for_each(|v| strip(v, k)),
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
    json!({ "lingua": get(app, "lingua"), "nome": get(app, "nome"), "vista": get(app, "vista"), "copertine": get(app, "copertine"), "densita": get(app, "densita"), "accento": get(app, "accento"), "colori": crate::extensions::colours(&app.db()).unwrap_or_default(), "sotto_copertina": get(app, "sotto_copertina"), "giorni_prestito": get(app, "giorni_prestito"), "primi_passi": "visti", "ultimo_backup": crate::catalog::today(),
        "discogs_token": have("discogs_token"), "tmdb_key": have("tmdb_key"), "comicvine_key": have("comicvine_key"), "google_key": have("google_key"), "area": "consulta", "versione": env!("CARGO_PKG_VERSION"), "rete": if g.manages { "gestisce" } else if g.lends() { "presta" } else { "guarda" }, "persona": g.reader.as_ref().map(|r| r["nome"].clone()) })
}

/// Whether a picture or a diary is of something who only looks may see: not of what is in the bin, of papers kept back, of a loan.
fn shown(app: &App, g: &Guest, p: &[&str], v: &str) -> bool {
    let c = app.db();
    let one = |sql: &str, x: &str| c.query_row(sql, [x], |r| r.get::<_, i64>(0)).ok();
    let book = |id: i64| crate::catalog::get(&c, id).is_ok();
    match p {
        ["covers", id] if id.starts_with('a') => one("SELECT unita_id FROM archivio_file WHERE file = ?", v).is_some_and(|u| archives::kind("units").and_then(|k| archives::get(&c, k, u, true)).is_ok()),
        // the face of a person is for who manages the library
        ["covers", id] if id.starts_with('p') => g.lends(),
        ["covers", id] if id.starts_with('f') => one("SELECT libro_id FROM foto WHERE file = ? AND prestito_id IS NULL", v).is_some_and(book),
        ["covers", id] if id.starts_with('m') => one("SELECT id FROM editori WHERE logo = ?", v).is_some(),
        ["covers", id] if id.starts_with('r') => one("SELECT id FROM autori WHERE ritratto = ?", v).is_some(),
        ["covers", id] if id.starts_with('e') => one("SELECT 1 FROM emeroteca_testate WHERE logo = ?1 UNION SELECT 1 FROM emeroteca_fascicoli WHERE copertina = ?1", v).is_some(),
        ["covers", id] | ["books", id, ..] if id.parse::<i64>().is_ok() || p[0] == "covers" => id.parse().is_ok_and(book),
        ["loans", id, ..] if id.parse::<i64>().is_ok() => one("SELECT libro_id FROM prestiti WHERE id = ?", id).is_some_and(book),
        ["digital", id, ..] => one("SELECT libro_id FROM digitali WHERE id = ?", id).is_some_and(book),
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
        ("POST", ["scan"]) => { let _one = lock(&app.home.reading); return app.handle_as(g.who(), r); }
        (_, ["net" | "api" | "settings" | "services" | "backup" | "restore" | "copies" | "import" | "export" | "program" | "ereaders" | "folders" | "news" | "site" | "update" | "notices" | "lock", ..]) => return no(),
        // whom the computer calls, with the keys it was given
        (_, ["librarything" | "friends" | "jellyfin" | "mastodon", ..]) => return no(),
        // whom the catalogues are asked about, and when, is chosen at the computer
        (_, ["releases", ..]) => return no(),
        // what is added to the program, and what it may do
        (_, ["extensions", ..]) => return no(),
        // whole archives, those kept back too; and what cannot be taken back
        (_, ["archives" | "periodicals", "import" | "export", ..]) | ("DELETE", ["trash" | "left", ..]) => return no(),
        // an issue of the news, which the reader opens as a file; and the programs of this computer, started only from it
        (_, ["digital", id, ..]) if id.starts_with('-') => return no(),
        // the words inside the files are looked for at the computer only
        (_, ["digital", "search" | "index", ..]) => return no(),
        (_, ["digital", _, "convert" | "editor", ..] | ["books", _, "send", ..]) => return no(),
        // who lives here, and what is kept from whom, is decided at the computer
        // how an item was before, and by whose hand it changed, is for who keeps the library and sits at its computer
        (_, ["books", _, "history", ..] | ["books", "history", ..]) => return no(),
        (_, ["books", "missing-media"] | ["books", _, "fill-media"] | ["series", _, "index"] | ["scan", "queue"] | ["readers", ..] | ["books", _, "hidden", ..] | ["people", _, "link", ..]) => return no(),
        // so is a tag that keeps something from somebody
        ("DELETE", ["tags", id]) if app.db().query_row("SELECT EXISTS (SELECT 1 FROM main.nascosti_tag WHERE tag_id = CAST(? AS INTEGER))", [id], |r| r.get(0)).unwrap_or(true) => return no(),
        _ => {}
    }
    // from here on the library is as this person sees it
    let _eyes = readers::As::new(g.who());
    if p.first() == Some(&"browse") {
        if g.reader.is_none() { return no(); }
        return app.handle_as(g.who(), r);
    }
    if g.manages {
        // a file of this computer is chosen only by who sits at it
        if p[0] == "digital" && r.method == "POST" && r.json().is_ok_and(|b| !b["percorso"].is_null()) { return no(); }
        return match app.handle_as(g.who(), r) { Reply::Json(s, mut v) => { if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f };
    }
    // what they would like to have: the title and whose it is, and nothing more
    if g.reader.is_some() && r.method == "POST" && p[..] == ["books"] {
        let Ok(Value::Object(mut b)) = r.json() else { return Reply::Json(422, json!({ "error": "Dati non validi." })) };
        b.retain(|k, _| ["titolo", "sottotitolo", "autori", "editori", "isbn13", "isbn10", "ean", "anno_pubblicazione", "tipo_media"].contains(&k.as_str()));
        b.insert("is_desiderata".into(), json!(1));
        r.body = Value::Object(b).to_string().into_bytes();
        return match app.handle_as(g.who(), r) { Reply::Json(s, mut v) => { hush(&mut v, true); if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f };
    }
    // one by one, so that what is added tomorrow stays shut until somebody thinks about it
    let looks = r.method == "GET" && match &p[..] {
        ["books"] | ["loans"] | ["parts"] | ["options"] | ["authors"] | ["publishers"] | ["genres"] | ["types"] | ["collections"] | ["series", "tree"] => true,
        ["books", "near"] | ["pocket"] | ["words"] => true,
        ["covers", id] => *id != "remote",
        ["books" | "collections" | "authors" | "publishers" | "series" | "shelves" | "genres", id] => id.parse::<i64>().is_ok(),
        ["books", _, "diary"] | ["books", _, "editions"] | ["series", _, "inside"] | ["codes"] => true,
        ["overview"] => true,
        ["digital", id, what] | ["digital", id, what, _] => id.parse::<i64>().is_ok() && crate::digital::GUESTS.contains(what) && get(app, "rete_file") == "1",
        // not the tags, nor the card of the day, which is somebody's diary
        ["overview", "autore" | "editore" | "collana" | "raccolta" | "genere"] => true,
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
    // somebody with a name here has a diary, votes and wishes of their own, and nothing else to change
    let own = g.reader.is_some() && match (r.method.as_str(), &p[..]) {
        ("GET" | "POST", ["timer"]) | ("GET", ["stats"] | ["stats", "reading"]) | ("PUT", ["goal", _] | ["books", _, "wish"]) => true,
        ("POST", ["books", _, "readings" | "sessions" | "notes"]) | ("PUT" | "DELETE", ["readings" | "sessions" | "notes", _]) | ("POST" | "PUT", ["books", _, "state"]) => true,
        ("PUT", ["books", _]) => r.json().ok().and_then(|b| b.as_object().map(|b| b.keys().all(|k| k != "desidera" && readers::OWN.iter().any(|x| x.0 == k)))).unwrap_or(false),
        _ => false,
    };
    let lends = g.lends() && match (r.method.as_str(), &p[..]) {
        ("GET", ["loans"] | ["loans", "people"] | ["people"] | ["owned"]) | ("POST", ["loans"] | ["desk"] | ["people"]) => true,
        // a mistake of their own of a moment ago is taken back; the history is of who keeps the library. The hour and the
        // hand are written by the library, never by who asks
        ("DELETE", ["loans", id]) => app.db().query_row("SELECT data_restituzione IS NULL AND created_at >= datetime('now', '-1 day') FROM prestiti WHERE id = ? AND lettore_id = ?", rusqlite::params![id, g.who().id], |r| r.get(0)).unwrap_or(false),
        // one that is over is put right only for a day: after that it is history, in its words too
        ("PUT", ["loans", id]) | ("POST", ["loans", id, "return" | "reopen"]) => match app.db().query_row("SELECT data_restituzione IS NULL OR coalesce(chiuso_il >= datetime('now', '-1 day'), 0) FROM prestiti WHERE id = ?", [id], |r| r.get(0)) { Ok(fresh) => fresh, Err(_) => return Reply::Json(404, json!({ "error": gone().msg })) },
        ("GET" | "PUT", ["people", id]) => id.parse::<i64>().is_ok(),
        _ => false,
    };
    if !(looks || own || lends) || r.q("cestino") == "1" { return no(); }
    if !shown(app, g, &p, r.q("v")) { return Reply::Json(404, json!({ "error": gone().msg })); }
    // who lends has to know who has what; the rest of what is private stays so
    if lends && p[0] != "books" {
        return match app.handle_as(g.who(), r) { Reply::Json(s, mut v) => { for k in ["prezzo", "value"] { strip(&mut v, k); } if s >= 500 { v["data"] = Value::Null; } Reply::Json(s, v) } f => f };
    }
    // the names of who has a book are not shown, so they cannot be searched for either
    if p[0] == "loans" { r.query.retain(|k, _| k == "libro"); }
    // how fast somebody reads is theirs to know
    if g.reader.is_none() { r.query.remove("ore"); }
    if ["archives", "books", "overview", "collections"].contains(&p[0]) { r.query.insert("pubblici".into(), "1".into()); }
    match app.handle_as(g.who(), r) {
        // nor is it said that a card is of somebody
        Reply::Json(_, v) if p[0] == "codes" && v["tipo"] == "persona" && !g.lends() => Reply::Json(404, json!({ "error": "Nessuna scheda ha questo codice." })),
        Reply::Json(s, mut v) => {
            // the files of a book are for the others only when its owner says so, and never where the reading got to
            let files = if p[0] == "books" && p.len() == 2 && get(app, "rete_file") == "1" { v["digitali"].take() } else { Value::Null };
            // what was highlighted in a file is somebody's reading, and words of a file that may be shut
            if let (true, ["books", _, "diary"], Some(l)) = (g.reader.is_none(), &p[..], v["appunti"].as_array_mut()) { l.retain(|x| x["da_file"] == 0); }
            hush(&mut v, g.reader.is_some());
            if let Value::Array(l) = files { v["digitali"] = l.iter().map(|f| json!({ "id": f["id"], "nome": f["nome"], "formato": f["formato"], "dimensione": f["dimensione"], "protetto": f["protetto"], "ascolto": f["ascolto"], "si_legge": f["si_legge"], "quando": f["quando"], "durata": f["durata"] })).collect(); }
            match &p[..] {
                ["loans"] => for x in v["items"].as_array_mut().into_iter().flatten() {
                    *x = json!({ "id": x["id"], "libro_id": x["libro_id"], "data_prestito": x["data_prestito"], "data_scadenza": x["data_scadenza"], "data_restituzione": x["data_restituzione"] });
                },
                ["publishers"] => for x in v["items"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) { contacts(x); },
                ["publishers" | "collections", _] => { v.as_object_mut().map(contacts); }
                ["stats"] => { v["totali"].as_object_mut().map(|o| o.remove("valore")); }
                // a dynamic collection may choose by what is not told here: a record names the lists by hand only
                ["books", _] => if let Some(l) = v["raccolte"].as_array_mut() { l.retain(|x| x["dinamica"] != true); },
                // which edition somebody read, and when, is not for who has no name here
                ["books", _, "editions"] if g.reader.is_none() => {
                    if !v["letta"].is_null() { v["letta"] = Value::Null; }
                    for x in v["items"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) { x.remove("letto"); x.remove("letto_il"); }
                }
                ["books", _, "diary"] if s == 200 && g.reader.is_some() => if let Some(l) = v["foto"].as_array_mut() { l.retain(|x| x["prestito_id"].is_null()); },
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

fn serve(s: &TcpStream, from: IpAddr, (port, wide): (u16, bool), app: &App, shut: &AtomicBool) -> std::io::Result<()> {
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
            let who = if !wide { Err(gone()) } else if !origin.is_empty() && !own(origin, h("host"), method) { Err(Error::new(403, "Indirizzo non valido.")) }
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
        else if url.starts_with("/api/v1/") {
            // a key is in no cookie: a page of another site has none to send. A program does not say where it comes from
            let origin = h("origin");
            let key = if !origin.is_empty() && !own(origin, h("host"), method) { Err(Error::new(403, "Indirizzo non valido.")) }
                else if !api::on(app) { Err(gone()) }
                else { waits(app, from).and_then(|()| api::known(app, h("authorization")).ok_or_else(|| { if !h("authorization").is_empty() { missed(app, from); } Error::new(401, "La chiave manca o non è valida.") })) };
            let len: u64 = h("content-length").parse().unwrap_or(0);
            match key {
                Err(e) => { if len <= 16 << 20 { std::io::copy(&mut r.by_ref().take(len), &mut std::io::sink())?; } let mut o = error(e); if o.status == 401 { o.more += "WWW-Authenticate: Bearer\r\n"; } o }
                Ok(_) if len > 16 << 20 => error(Error::new(413, "Il file è troppo grande.")),
                Ok(k) => {
                    slow.more(300);
                    let mut body = vec![];
                    r.by_ref().take(len).read_to_end(&mut body)?;
                    if (body.len() as u64) < len { return Ok(()); }
                    carried(api::door(app, &k, Req::new(method, url, body)), false)
                }
            }
        }
        // with the house shut, the door is only for who has a key
        else if !wide { error(gone()) }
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
                let r = Req::new(method, url, body);
                if r.path == "/api/borrower" || r.path.starts_with("/api/borrower/") { borrower(app, from, h("cookie"), r) } else { reply(app, from, h("user-agent"), guest, r) }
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
#[path = "../tests/common/table.rs"]
mod table;
#[cfg(test)]
mod tests {
    use super::*;
    /// The card of the day is a diary: what was read and when, what was written down, to whom something went.
    #[test]
    fn the_card_of_the_day_is_of_nobody_who_only_looks() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") };
        let then = chrono::Local::now().date_naive() - chrono::Months::new(24);
        let book = own("POST", "/api/books", json!({ "titolo": "Un diario segreto" }))["id"].clone();
        own("POST", &format!("/api/books/{book}/readings"), json!({ "inizio": then.to_string(), "fine": then.to_string() }));
        own("POST", &format!("/api/books/{book}/notes"), json!({ "testo": "Parole mie", "citazione": 1 }));
        let anna = own("POST", "/api/readers", json!({ "nome": "Anna" }))["id"].as_i64().unwrap();
        let guest = |manages, reader| Guest { id: String::new(), manages, reader };
        let seen = |g: &Guest, m: &str, p: &str| match answer(&app, g, Req::new(m, p, b"{}".to_vec())) { Reply::Json(s, v) => (s, v), _ => panic!("a file") };
        for g in [guest(false, None), guest(false, Some(json!({ "id": anna, "nome": "Anna" })))] {
            for m in ["GET", "POST", "PUT"] { let (s, v) = seen(&g, m, "/api/overview/today"); assert!(s == 403 && !v.to_string().contains("segreto") && !v.to_string().contains("Parole"), "{m}: {s} {v}"); }
        }
        // asking did not choose the quotation of the day for who keeps the library
        assert!(get(&app, "citazione_giorno").is_empty());
        // the lists to choose from are still there, one by one; whoever keeps the library from a phone has the card too
        for k in ["autore", "editore", "collana", "raccolta", "genere"] { assert_eq!(seen(&guest(false, None), "GET", &format!("/api/overview/{k}")).0, 200, "{k}"); }
        assert_eq!(seen(&guest(false, None), "GET", "/api/overview/tag").0, 403);
        assert_eq!(seen(&guest(true, None), "GET", "/api/overview/today").1["citazione"]["testo"], "Parole mie");
    }
    /// Every address that only reads, asked by who has no name here, of a library where each private thing has a word of
    /// its own. An address added tomorrow is tried without anybody remembering it: none may say one of those words.
    #[test]
    fn no_address_tells_a_guest_what_is_private() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v["id"].as_i64().unwrap_or(0) } _ => panic!("a file") };
        let field = own("POST", "/api/fields", json!({ "nome": "qxjcampo", "tipo": "testo" }));
        let book = own("POST", "/api/books", json!({ "titolo": "Aperto a tutti", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "collana": "Oscar", "preqxjo": 4321.5, "from_where": "qxjnegozio", "proprietario": "qxjproprietario",
            "private_comment": "qxjcommento", "tag": ["qxjtag"], "campi": { field.to_string(): "qxjvalore" } }));
        own("PUT", "/api/publishers/1", json!({ "nome": "Bompiani", "telefono": "qxjtelefono", "email": "qxj@posta.it", "note": "qxjnota" }));
        own("POST", &format!("/api/books/{book}/readings"), json!({ "inizio": "1987-06-01", "fine": "1987-06-05", "nota": "qxjlettura" }));
        own("POST", &format!("/api/books/{book}/sessions"), json!({ "giorno": "1987-06-03", "pagine": 7, "nota": "qxjseduta" }));
        own("POST", &format!("/api/books/{book}/notes"), json!({ "testo": "qxjappunto" }));
        let person = own("POST", "/api/people", json!({ "nome": "qxjpersona", "contatti": "qxjcontatto", "nota": "qxjnotapersona" }));
        own("POST", "/api/loans", json!({ "libro_id": book, "persona_id": person, "note": "qxjprestito" }));
        let gone = own("POST", "/api/books", json!({ "titolo": "qxjuscito" }));
        own("POST", &format!("/api/books/{gone}/leave"), json!({ "motivo": "venduto", "a_chi": "qxjcompratore", "nota": "qxjnotauscita" }));
        let bin = own("POST", "/api/books", json!({ "titolo": "qxjcestino" }));
        own("DELETE", &format!("/api/books/{bin}"), Value::Null);
        let wish = own("POST", "/api/books", json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
        own("PUT", &format!("/api/books/{wish}/order"), json!({ "acquisto": "ordinato", "nota_ordine": "qxjordine", "from_where": "qxjnegozio" }));
        own("POST", "/api/collections", json!({ "nome": "Dinamica", "regole": "q=qxjregola" }));
        own("PUT", &format!("/api/books/{book}"), json!({ "edizione": "Seconda" }));
        let guest = Guest { id: String::new(), manages: false, reader: None };
        let all = super::table::table();
        let read: Vec<&String> = all.iter().filter(|(m, _)| m == "GET").map(|(_, p)| p).collect();
        assert!(read.len() > 120, "{}", read.len());
        let (mut open, mut told) = (0, vec![]);
        for p in read {
            // with a word to look for, and an answer that would leave nothing out
            for q in ["", "?q=qxj", "?per=200&cestino=0&desiderata=1&pubblici=0"] {
                let said = match answer(&app, &guest, Req::new("GET", &format!("/api/{p}{q}"), vec![])) {
                    Reply::Json(s, v) => { if s < 300 { open += 1; } v.to_string() }
                    Reply::File { name, bytes, .. } => name + &String::from_utf8_lossy(&bytes),
                    Reply::Disk { name, .. } => name,
                };
                // the words it was asked with come back in no answer either
                for secret in ["qxj", "4321", "1987-06"] {
                    if let Some(at) = said.find(secret) { let near = |n: usize| (0..=n).rev().find(|i| said.is_char_boundary(*i)).unwrap_or(0); told.push(format!("GET /api/{p}{q}: …{}…", &said[near(at.saturating_sub(60))..near((at + 40).min(said.len()))])); }
                }
            }
        }
        assert!(told.is_empty(), "{}", told.join("\n"));
        assert!(open > 45, "the library is open, and says what it may: {open}");
    }
    #[test]
    fn the_order_of_a_list_does_not_tell_what_its_items_do_not() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!() };
        for (t, day) in [("Uno", "2003-03-03"), ("Due", "2001-01-01"), ("Tre", "2002-02-02")] { own("POST", "/api/books", json!({ "titolo": t, "stato_lettura": "letto", "date_read": day })); }
        for (t, day) in [("Quattro", "2030-03-03"), ("Cinque", "2030-01-01"), ("Sei", "2030-02-02")] {
            let w = own("POST", "/api/books", json!({ "titolo": t, "is_desiderata": 1 }))["id"].clone();
            own("PUT", &format!("/api/books/{w}/order"), json!({ "acquisto": "in_arrivo", "atteso_il": day }));
        }
        let read = own("POST", "/api/collections", json!({ "nome": "Appena letti", "regole": "stato=letto&sort=letto" }))["id"].clone();
        let anna = own("POST", "/api/readers", json!({ "nome": "Anna" }));
        let titles = |v: &Value| v.as_array().unwrap().iter().map(|b| b["titolo"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let asked = |g: &Guest, p: &str| match answer(&app, g, Req::new("GET", p, vec![])) { Reply::Json(200, v) => v, _ => panic!("{p}") };
        let nobody = Guest { id: String::new(), manages: false, reader: None };
        for p in ["/api/books?stato=letto&desiderata=0&sort=letto".to_string(), "/api/books?stato=letto&desiderata=0&sort=letto&dir=desc".into(), format!("/api/books?raccolta={read}&sort=raccolta")] {
            assert_eq!(titles(&asked(&nobody, &p)["items"]), ["Tre", "Due", "Uno"], "{p}: as they were added");
        }
        assert_eq!(titles(&asked(&nobody, "/api/collections")["items"][0]["facce"]), ["Tre", "Due", "Uno"]);
        assert_eq!(titles(&asked(&nobody, "/api/books?desiderata=casa&sort=atteso")["items"]), ["Sei", "Cinque", "Quattro"]);
        // at the computer the same words order the list, and whoever has a name here orders it by their own days
        assert_eq!(titles(&own("GET", "/api/books?stato=letto&desiderata=0&sort=letto", Value::Null)["items"]), ["Due", "Tre", "Uno"]);
        assert_eq!(titles(&own("GET", "/api/books?desiderata=1&sort=atteso", Value::Null)["items"]), ["Cinque", "Sei", "Quattro"]);
        let anna = Guest { id: String::new(), manages: false, reader: Some(anna) };
        for (id, day) in [(1, "2011-01-01"), (2, "2012-01-01")] { assert!(matches!(answer(&app, &anna, Req::new("PUT", &format!("/api/books/{id}"), json!({ "stato_lettura": "letto", "date_read": day }).to_string().into_bytes())), Reply::Json(200, _))); }
        assert_eq!(titles(&asked(&anna, "/api/books?stato=letto&sort=letto")["items"]), ["Uno", "Due"]);
    }
    #[test]
    fn who_only_looks_is_not_told_how_a_collection_chooses_nor_how_a_shelf_was_found() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") };
        let shelf = own("POST", "/api/shelves", json!({ "nome": "Sala", "tipo": "mensola", "larghezza_cm": 80 }))["id"].clone();
        let book = own("POST", "/api/books", json!({ "titolo": "Dono", "stato_lettura": "da_leggere", "posizione_id": shelf, "tag": ["regalo"] }))["id"].clone();
        let tag = own("GET", &format!("/api/books/{book}"), Value::Null)["tag"][0]["id"].clone();
        own("PUT", &format!("/api/shelves/{shelf}/check"), json!({ "codici": [] }));
        let [by_state, by_tag] = [format!("stato=da_leggere&posizione={shelf}"), format!("tag={tag}")].map(|r| own("POST", "/api/collections", json!({ "nome": r, "regole": r }))["id"].clone());
        let by_hand = own("POST", "/api/collections", json!({ "nome": "A mano", "libri": [book] }))["id"].clone();
        let seen = |g: &Guest, m: &str, p: &str| match answer(&app, g, Req::new(m, p, b"{}".to_vec())) { Reply::Json(s, v) => (s, v), _ => panic!("a file") };
        let (looks, manages) = (Guest { id: String::new(), manages: false, reader: None }, Guest { id: String::new(), manages: true, reader: None });
        // the place is there, not its width nor the day and the outcome of its check
        let (s, v) = seen(&looks, "GET", &format!("/api/shelves/{shelf}"));
        assert!(s == 200 && v["nome"] == "Sala" && ["larghezza_cm", "riscontro_il", "riscontro_esito"].iter().all(|k| v.get(*k).is_none()), "{v}");
        assert!(seen(&manages, "GET", &format!("/api/shelves/{shelf}")).1["larghezza_cm"] == 80.0);
        for (m, p) in [("GET", "/api/shelves/fit?cm=2".to_string()), ("GET", format!("/api/shelves/{shelf}/room")), ("POST", format!("/api/shelves/{shelf}/check")), ("PUT", format!("/api/shelves/{shelf}/check")), ("PUT", format!("/api/shelves/{shelf}/width")), ("POST", format!("/api/collections/{by_state}/fix"))] {
            assert_eq!(seen(&looks, m, &p).0, 403, "{m} {p}");
        }
        assert_eq!(seen(&manages, "GET", "/api/shelves/fit?cm=2").1["items"][0]["id"], shelf);
        // a dynamic collection holds what its rules find among what is shown; one that chooses by a tag, which is not told, holds nothing
        let (_, all) = seen(&looks, "GET", "/api/collections");
        let n = |id: &Value| all["items"].as_array().unwrap().iter().find(|x| x["id"] == *id).map(|x| (x["libri"].clone(), x.get("regole").is_none())).unwrap();
        assert_eq!([n(&by_state), n(&by_tag), n(&by_hand)], [(json!(1), true), (json!(0), true), (json!(1), true)], "{all}");
        let total = |g: &Guest, id: &Value| seen(g, "GET", &format!("/api/books?raccolta={id}")).1["total"].clone();
        assert_eq!([total(&looks, &by_state), total(&looks, &by_tag), total(&looks, &by_hand), total(&manages, &by_tag)], [json!(1), json!(0), json!(1), json!(1)]);
        let (s, v) = seen(&looks, "GET", &format!("/api/collections/{by_tag}"));
        assert!(s == 200 && v["dinamica"] == true && v.get("regole").is_none() && v.get("rotte").is_none(), "{v}");
        assert!(seen(&manages, "GET", &format!("/api/collections/{by_tag}")).1["regole"] == format!("tag={tag}"));
        // and a record names only the lists somebody made by hand
        let (_, v) = seen(&looks, "GET", &format!("/api/books/{book}"));
        assert_eq!(v["raccolte"], json!([{ "id": by_hand, "nome": "A mano" }]));
        assert_eq!(seen(&manages, "GET", &format!("/api/books/{book}")).1["raccolte"].as_array().map(Vec::len), Some(3));
    }
    #[test]
    fn who_only_looks_is_told_nothing_of_what_left_of_the_orders_and_of_what_was_spent() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") };
        let sold = own("POST", "/api/books", json!({ "titolo": "Venduto", "prezzo": 9, "data_acquisizione": "2025-01-01", "from_where": "Mercatino" }))["id"].clone();
        let out = own("POST", &format!("/api/books/{sold}/leave"), json!({ "motivo": "venduto", "giorno": "2025-02-02", "a_chi": "Marta", "prezzo": 5 }))["id"].clone();
        let here = own("POST", "/api/books", json!({ "titolo": "In casa", "prezzo": 3, "from_where": "Mercatino" }))["id"].clone();
        let wish = own("POST", "/api/books", json!({ "titolo": "Atteso", "is_desiderata": 1 }))["id"].clone();
        own("POST", "/api/books", json!({ "titolo": "Solo desiderato", "is_desiderata": 1 }));
        own("PUT", &format!("/api/books/{wish}/order"), json!({ "acquisto": "ordinato", "from_where": "Mercatino", "prezzo": 7, "nota_ordine": "N. 1" }));
        own("PUT", "/api/settings", json!({ "budget_mese": "100" }));
        let anna = own("POST", "/api/readers", json!({ "nome": "Anna", "livello": "presta" }));
        let seen = |g: &Guest, m: &str, p: &str| match answer(&app, g, Req::new(m, p, b"{}".to_vec())) { Reply::Json(s, v) => (s, v), _ => panic!("a file") };
        let guest = |manages: bool, reader: Option<Value>| Guest { id: String::new(), manages, reader };
        let (looks, lends, manages) = (guest(false, None), guest(false, Some(anna)), guest(true, None));
        let shut = [("GET", "/api/left".to_string()), ("GET", format!("/api/left/{out}")), ("GET", "/api/left/had?titolo=Venduto".into()), ("GET", "/api/stats/left".into()), ("GET", "/api/stats/budget".into()), ("GET", "/api/orders".into()),
            ("GET", format!("/api/books/{wish}/order")), ("PUT", format!("/api/books/{wish}/order")), ("POST", format!("/api/books/{here}/leave")), ("DELETE", format!("/api/books/{sold}/leave")), ("DELETE", format!("/api/left/{out}"))];
        for g in [&looks, &lends] { for (m, p) in &shut { assert_eq!(seen(g, m, p).0, 403, "{m} {p}"); } }
        // asking the lists by the state of an order or by the shop tells nothing: all the wishes, all the items
        let total = |g: &Guest, q: &str| seen(g, "GET", &format!("/api/books?{q}")).1["total"].clone();
        for g in [&looks, &lends] {
            assert_eq!([total(g, "desiderata=casa&acquisto=ordinato"), total(g, "desiderata=casa&acquisto=nessuno"), total(g, "desiderata=0&negozio=Mercatino"), total(g, "desiderata=0&senza_negozio=1")], [json!(2), json!(2), json!(1), json!(1)]);
            let (s, v) = seen(g, "GET", &format!("/api/books/{wish}"));
            assert!(s == 200 && ["acquisto", "nota_ordine", "ordinato_il", "atteso_il", "from_where", "prezzo"].iter().all(|k| v.get(*k).is_none()), "{v}");
            assert!(seen(g, "GET", "/api/settings").1.get("budget_mese").is_none());
            assert_eq!(seen(g, "GET", &format!("/api/books/{sold}")).0, 404, "what left is not in the collection");
        }
        // who manages the library from a telephone sees it all, and takes nothing away for good
        assert_eq!([total(&manages, "desiderata=casa&acquisto=ordinato"), total(&manages, "desiderata=0&negozio=Mercatino"), total(&manages, "desiderata=0&senza_negozio=1")], [json!(1), json!(1), json!(0)]);
        let (s, v) = seen(&manages, "GET", "/api/left");
        assert!(s == 200 && v["total"] == 1 && v["items"][0]["a_chi"] == "Marta" && v["totali"]["ricavato"] == 5.0, "{v}");
        assert!(seen(&manages, "GET", "/api/stats/budget?anno=2025").1["totali"]["speso"] == 9.0 && seen(&manages, "GET", "/api/orders").1["impegnato"] == 7.0);
        assert_eq!(seen(&manages, "DELETE", &format!("/api/left/{out}")).0, 403);
        assert_eq!(seen(&manages, "DELETE", &format!("/api/books/{sold}/leave")).0, 200);
    }
    #[test]
    fn a_book_is_opened_for_one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        app.db().execute("INSERT INTO impostazioni (chiave, valore) VALUES ('rete_file', '1')", []).unwrap();
        let req = |what: &str| Req::new("GET", &format!("/api/digital/1/{what}"), vec![]);
        for manages in [false, true] {
            let g = Guest { id: String::new(), manages, reader: None };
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
    #[test]
    fn the_words_inside_the_books_are_looked_for_at_the_computer_only() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        app.db().execute("INSERT INTO impostazioni (chiave, valore) VALUES ('rete_file', '1')", []).unwrap();
        for manages in [false, true] {
            let g = Guest { id: String::new(), manages, reader: None };
            for (m, p) in [("GET", "/api/digital/search"), ("GET", "/api/digital/index"), ("POST", "/api/digital/index/step"), ("POST", "/api/digital/index/rebuild"), ("POST", "/api/import/clippings/look"), ("POST", "/api/import/clippings"), ("POST", "/api/import/clippings/undo"), ("GET", "/api/import/clippings")] {
                assert!(matches!(answer(&app, &g, Req::new(m, p, vec![])), Reply::Json(403, _)), "{m} {p} (manages: {manages})");
            }
        }
        assert!(!dir.path().join(crate::fulltext::FILE).exists(), "and nothing was started");
    }
    /// What there is to say, and what the system was told, is of the computer of the library: not even who manages from a phone.
    #[test]
    fn the_notices_are_closed_to_everybody() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        for manages in [false, true] {
            let g = Guest { id: String::new(), manages, reader: None };
            for (m, p) in [("GET", "/api/notices"), ("POST", "/api/notices/seen"), ("POST", "/api/notices/due"), ("POST", "/api/notices/sent")] {
                let Reply::Json(s, _) = answer(&app, &g, Req::new(m, p, b"{}".to_vec())) else { panic!("{m} {p}") };
                assert_eq!(s, 403, "{m} {p} manages={manages}");
            }
        }
        assert_eq!(app.db().query_row("SELECT count(*) FROM avvisi", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }
    #[test]
    fn a_move_is_for_who_manages_the_library() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let Reply::Json(_, anna) = app.handle_as(readers::FAR, Req::new("POST", "/api/readers", br#"{"nome":"Anna","livello":"presta"}"#.to_vec())) else { panic!() };
        let status = |g: &Guest, m: &str, p: &str, body: &str| match answer(&app, g, Req::new(m, p, body.as_bytes().to_vec())) { Reply::Json(s, v) => (s, v), _ => (200, Value::Null) };
        let keeper = Guest { id: String::new(), manages: true, reader: None };
        // who manages packs from the phone in their hand, and prints the paper of the boxes
        let (s, m) = status(&keeper, "POST", "/api/moving", r#"{"nome":"Casa nuova"}"#);
        assert!(s == 200 && m["id"] == 1, "{s} {m}");
        assert_eq!(status(&keeper, "POST", "/api/moving/1/boxes", "{}").0, 200);
        for p in ["/api/moving", "/api/moving/boxes/1", "/api/moving/1/paper?cosa=riepilogo", "/api/labels?cosa=scatole&trasloco=1"] { assert_eq!(status(&keeper, "GET", p, "").0, 200, "{p}"); }
        // who only looks, and who only lends, find it shut: reading, packing, the paper and the end of it
        for g in [Guest { id: String::new(), manages: false, reader: None }, Guest { id: String::new(), manages: false, reader: Some(anna) }] {
            for (m, p) in [("GET", "/api/moving"), ("POST", "/api/moving"), ("GET", "/api/moving/1"), ("PUT", "/api/moving/1"), ("GET", "/api/moving/boxes/1"), ("POST", "/api/moving/boxes/1/pack"), ("POST", "/api/moving/back"), ("POST", "/api/moving/1/boxes"),
                ("POST", "/api/moving/1/shelf"), ("POST", "/api/moving/1/arrive"), ("GET", "/api/moving/plan?posto=1"), ("GET", "/api/moving/1/paper?cosa=valori"), ("GET", "/api/labels?cosa=scatole&trasloco=1"), ("POST", "/api/moving/1/close"), ("DELETE", "/api/moving/1")] {
                assert_eq!(status(&g, m, p, "{}").0, 403, "{m} {p}");
            }
        }
        assert!(status(&keeper, "GET", "/api/moving", "").1["aperto"]["scatole"].as_array().is_some_and(|b| b.len() == 1));
    }
    #[test]
    fn the_history_of_an_item_is_closed_to_everybody() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let own = |m: &str, p: &str, b: Value| match app.handle(Req::new(m, p, b.to_string().into_bytes())) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") };
        let book = own("POST", "/api/books", json!({ "titolo": "Prima" }))["id"].clone();
        let group = own("PUT", &format!("/api/books/{book}"), json!({ "titolo": "Dopo" }))["gruppo"].clone();
        let row = own("GET", &format!("/api/books/{book}/history"), json!({}))["items"][0]["campi"][0]["id"].clone();
        assert!(group.is_i64() && row.is_i64());
        for manages in [false, true] {
            let g = Guest { id: String::new(), manages, reader: None };
            for (m, p) in [("GET", format!("/api/books/{book}/history")), ("POST", format!("/api/books/{book}/history/{row}/restore")), ("POST", format!("/api/books/{book}/history/group/{group}/restore")), ("POST", format!("/api/books/history/group/{group}/restore"))] {
                let Reply::Json(s, _) = answer(&app, &g, Req::new(m, &p, b"{}".to_vec())) else { panic!("{m} {p}") };
                assert_eq!(s, 403, "{m} {p} manages={manages}");
            }
        }
        // what is changed from another device of the house is written all the same, for who sits at the computer
        let Reply::Json(s, v) = answer(&app, &Guest { id: String::new(), manages: true, reader: None }, Req::new("PUT", &format!("/api/books/{book}"), json!({ "titolo": "Da lontano" }).to_string().into_bytes())) else { panic!() };
        assert!(s == 200 && v["titolo"] == "Da lontano", "{v}");
        let h = own("GET", &format!("/api/books/{book}/history"), json!({}));
        assert!(h["total"] == 2 && h["items"][0]["campi"][0]["dopo"] == "Da lontano" && h["items"][1]["campi"][0]["prima"] == "Prima", "{h}");
    }
    /// The lock of the window is of who sits at the computer: from the house it is neither read, nor set, nor opened,
    /// nor taken away, whether there is one or not and whether the window is shut or not.
    #[test]
    fn the_lock_of_the_window_is_closed_to_everybody() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let all = [("GET", "/api/lock"), ("PUT", "/api/lock"), ("POST", "/api/lock/open"), ("POST", "/api/lock/close"), ("POST", "/api/lock/remove")];
        let tried = |when: &str| for manages in [false, true] {
            let g = Guest { id: String::new(), manages, reader: None };
            for (m, p) in all {
                let Reply::Json(s, v) = answer(&app, &g, Req::new(m, p, br#"{"password":"una parola lunga","attuale":"una parola lunga"}"#.to_vec())) else { panic!("{m} {p}") };
                assert!(s == 403 && !v.to_string().contains("chiuso"), "{when}: {m} {p} manages={manages}: {s} {v}");
            }
        };
        tried("no lock");
        assert!(!crate::lock::set(&app), "nobody set one from the house");
        let Reply::Json(200, _) = app.handle(Req::new("PUT", "/api/lock", br#"{"password":"una parola lunga"}"#.to_vec())) else { panic!() };
        let kept = db::setting(&app.db(), crate::lock::KEY).unwrap();
        tried("open");
        assert!(crate::lock::close(&app).unwrap());
        tried("shut");
        assert!(crate::lock::shut(&app) && db::setting(&app.db(), crate::lock::KEY).unwrap() == kept, "and it is as it was");
        // the house goes on as before behind a shut window: it has a door and a password of its own
        let g = Guest { id: String::new(), manages: false, reader: None };
        let Reply::Json(s, _) = answer(&app, &g, Req::new("GET", "/api/books", vec![])) else { panic!() };
        assert_eq!(s, 200);
        let Reply::Json(s, _) = app.handle(Req::new("GET", "/api/books", vec![])) else { panic!() };
        assert_eq!(s, 423);
    }
}
