//! The window of this computer: its lock, and what it does when it is put away.
//!
//! The lock is a password asked when the program opens, and again when nobody has touched it for the minutes chosen:
//! the page counts them, here is only whether the window is shut. While it is shut the door of this computer
//! (`App::handle`) answers the lock and nothing else: see `gate`. It keeps the other people of the house out of the
//! window. It is not a safe: the file of the library is not encrypted, the home network and the keys of the API have
//! doors and passwords of their own, and a command in a terminal of this computer takes the lock away (`unlock` in
//! cli.rs), which is the way out for who forgot the password.
//!
//! The password is kept as the one of the home network is, by the same functions (`home::seal`, `home::opens`), and
//! the wrong attempts are slowed down by the same count. Nothing of this leaves the computer: `exchange::KEYS`.
use crate::{copies, db, home, App, Error, Reply, Req, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{net::{IpAddr, Ipv4Addr}, sync::atomic::{AtomicBool, Ordering}};

/// The password, stretched. Never among the settings the pages read and write: it changes only through `route`.
pub const KEY: &str = "blocco";
/// The minutes without a key or a pointer after which the page shuts the window. Empty: never.
pub const AFTER: &str = "blocco_dopo";
/// Whether the window shuts when it is hidden behind its icon.
pub const HIDDEN: &str = "blocco_nascosta";
/// Whether the icon is shown beside the clock of the system, and whether the program stays there when the window is closed.
pub const ICON: &str = "icona_barra";
pub const STAYS: &str = "resta_aperto";
/// Twelve hours: more than that is never.
const MOST: u32 = 720;
/// Who sits at the window, in the count of the wrong attempts: an address no device of the house can come from.
const HERE: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);

/// Whether the window is shut. Kept in memory alone: a program that starts on a library with a lock starts shut.
#[derive(Default)]
pub struct Lock { shut: AtomicBool }
impl Lock {
    pub(crate) fn starting(c: &Connection) -> Res<Lock> { Ok(Lock { shut: AtomicBool::new(sealed(c)?.is_some()) }) }
}

fn sealed(c: &Connection) -> Res<Option<String>> { Ok(db::setting(c, KEY)?.filter(|s| !s.is_empty())) }
/// Whether there is a lock.
pub fn set(app: &App) -> bool { sealed(&app.db()).is_ok_and(|s| s.is_some()) }
/// Whether the window is shut now.
pub fn shut(app: &App) -> bool { app.lock.shut.load(Ordering::SeqCst) }
fn turn(app: &App, shut: bool) { app.lock.shut.store(shut, Ordering::SeqCst); }

/// What the settings above may be.
pub fn valid(k: &str, v: &str) -> bool {
    match k {
        AFTER => v.is_empty() || v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<u32>().is_ok_and(|n| (1..=MOST).contains(&n)),
        HIDDEN | ICON | STAYS => matches!(v, "" | "1"),
        _ => true,
    }
}

/// What the door of this computer says while the window is shut: nothing, to anything but the lock itself. It stands
/// before the table of the routes, so an address added tomorrow is closed without anybody remembering it here.
pub(crate) fn gate(app: &App, r: &Req) -> Option<Reply> {
    if !shut(app) { return None; }
    if matches!((r.method.as_str(), r.parts().as_deref()), ("GET", Some(["lock"])) | ("POST", Some(["lock", "open" | "close"]))) { return None; }
    // taken away from a terminal or by hand in the file while the program was running: there is nothing left to open with
    if sealed(&app.db()).is_ok_and(|s| s.is_none()) { turn(app, false); return None; }
    Some(Reply::Json(423, json!({ "error": Error::new(423, "Pinakes è bloccato.").msg, "data": null })))
}

/// Shuts the window, if there is a lock to open it again with. Says whether it is shut.
pub fn close(app: &App) -> Res<bool> {
    let is = sealed(&app.db())?.is_some();
    turn(app, is);
    Ok(is)
}

/// Whether the word is the password. The wrong ones are counted, and after a few there is a wait, for the right one too.
fn tried(app: &App, word: Option<&str>, field: &str) -> Res<()> {
    home::waits(app, HERE).map_err(|e| e.with(json!({ "attesa": home::wait(app, HERE) })))?;
    let kept = sealed(&app.db())?.unwrap_or_default();
    if word.is_some_and(|w| w.len() <= 1000 && home::opens(w, &kept)) { home::right(app, HERE); return Ok(()); }
    home::missed(app, HERE);
    Err(Error::new(403, "Password sbagliata.").with(json!({ "field": field })))
}

fn open(app: &App, word: Option<&str>) -> Res<()> {
    if sealed(&app.db())?.is_some() { tried(app, word, "password")?; }
    turn(app, false);
    Ok(())
}

/// A new password: the first one is chosen by who is at the open window, another one by who knows the present one.
fn change(app: &App, b: &Value) -> Res<()> {
    let new = b["password"].as_str().unwrap_or("");
    if new.chars().count() < 8 { return Err(Error::new(422, "La password deve avere almeno 8 caratteri.").with(json!({ "field": "password" }))); }
    if new.len() > 1000 { return Err(Error::new(422, "Valore non valido.").with(json!({ "field": "password" }))); }
    if sealed(&app.db())?.is_some() { tried(app, b["attuale"].as_str(), "attuale")?; }
    db::set_setting(&app.db(), KEY, &home::seal(new)?)
}

fn remove(app: &App, present: Option<&str>) -> Res<()> {
    if sealed(&app.db())?.is_some() { tried(app, present, "attuale")?; }
    app.db().execute("DELETE FROM impostazioni WHERE chiave = ?", [KEY])?;
    turn(app, false);
    Ok(())
}

/// The way out for who forgot the password: the lock goes, after a copy of the library. Only a command in a terminal
/// of this computer comes here (cli.rs): no address leads to it. Gives the name of the copy, when one was made.
pub fn forget(app: &App) -> Res<Option<String>> {
    let c = app.db();
    if sealed(&c)?.is_none() { return Err(Error::new(409, "Non c'è nessun blocco da togliere.")); }
    let copy = copies::make(app, &c, "blocco")?;
    c.execute("DELETE FROM impostazioni WHERE chiave = ?", [KEY])?;
    drop(c);
    turn(app, false);
    home::right(app, HERE);
    app.log("the lock of the window was taken away from a terminal");
    Ok(copy)
}

/// What the screen of the lock needs to draw itself, and nothing of the library; to the open window, also what was chosen.
fn state(app: &App) -> Res<Value> {
    let c = app.db();
    let get = |k: &str| -> Res<String> { Ok(db::setting(&c, k)?.unwrap_or_default()) };
    let is = sealed(&c)?.is_some();
    if !is { turn(app, false); }
    let mut v = json!({ "chiuso": shut(app), "attesa": home::wait(app, HERE), "lingua": get("lingua")?, "tema": get("tema")?, "accento": get("accento")? });
    if !shut(app) {
        v["impostato"] = json!(is);
        v["dopo"] = json!(get(AFTER)?);
        v["nascosta"] = json!(get(HIDDEN)? == "1");
    }
    Ok(v)
}

/// "/api/lock": the only addresses a shut window answers are the first three.
pub(crate) fn route(app: &App, m: &str, rest: &[&str], r: &Req) -> Res<Value> {
    match (m, rest) {
        ("GET", []) => state(app),
        ("POST", ["open"]) => { open(app, r.json()?["password"].as_str())?; Ok(json!({ "chiuso": false })) }
        ("POST", ["close"]) => Ok(json!({ "chiuso": close(app)? })),
        ("PUT", []) => { change(app, &r.json()?)?; Ok(json!({ "impostato": true })) }
        ("POST", ["remove"]) => { remove(app, r.json()?["attuale"].as_str())?; Ok(json!({ "impostato": false })) }
        _ => Err(Error::new(404, "Elemento non trovato.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wait after the wrong attempts ends: the right word opens again, and the count starts anew.
    #[test]
    fn after_the_wait_the_password_opens_again() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        change(&app, &json!({ "password": "una parola lunga" })).unwrap();
        close(&app).unwrap();
        for _ in 0..5 { assert_eq!(open(&app, Some("sbagliata")).unwrap_err().status, 403); }
        let e = open(&app, Some("una parola lunga")).unwrap_err();
        assert!(e.status == 429 && e.data["attesa"].as_u64().is_some_and(|s| (55..=60).contains(&s)), "{} {}", e.status, e.data);
        // a sixth wrong one while waiting does not make the wait longer: it is not even looked at
        assert_eq!(open(&app, Some("sbagliata")).unwrap_err().status, 429);
        home::rewind(&app, HERE);
        assert_eq!(home::wait(&app, HERE), 0);
        // the wait is over, the count is not: one more wrong word and the next wait is two minutes
        assert_eq!(open(&app, Some("sbagliata")).unwrap_err().status, 403);
        assert!((115..=120).contains(&home::wait(&app, HERE)), "{}", home::wait(&app, HERE));
        home::rewind(&app, HERE);
        open(&app, Some("una parola lunga")).unwrap();
        assert!(!shut(&app));
        close(&app).unwrap();
        for _ in 0..4 { assert_eq!(open(&app, Some("sbagliata")).unwrap_err().status, 403); }
        open(&app, Some("una parola lunga")).unwrap();
    }

    /// The count of the window is its own: a phone that gets the password of the house wrong does not shut the
    /// person at the computer out, and the other way round.
    #[test]
    fn the_house_and_the_window_do_not_count_together() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        change(&app, &json!({ "password": "una parola lunga" })).unwrap();
        close(&app).unwrap();
        let phone: IpAddr = "192.168.1.20".parse().unwrap();
        for _ in 0..6 { home::missed(&app, phone); }
        assert!(home::wait(&app, phone) > 0 && home::wait(&app, HERE) == 0);
        open(&app, Some("una parola lunga")).unwrap();
        assert!(home::wait(&app, phone) > 0, "and opening the window forgives nobody else");
    }
}
