//! Pinakes Desktop core: a personal library in one SQLite file.
// `re!` keeps what it compiles: in a loop too it is built once
#![allow(clippy::regex_creation_in_loops)]
#[macro_use]
pub mod text;
pub mod archives;
pub mod authors;
pub mod borrow;
pub mod archive_xml;
pub mod catalog;
pub mod collections;
pub mod copies;
pub mod db;
pub mod dewey;
pub mod desk;
pub mod emeroteca;
mod emeroteca_io;
pub mod europeana;
pub mod exchange;
pub mod history;
pub mod exemplars;
mod api;
pub mod cli;
pub mod home;
pub mod isbn;
pub mod items;
pub mod labels;
pub mod lang;
pub mod loans;
pub mod figures;
pub mod media;
pub mod names;
pub mod people;
mod pictures;
mod pocket;
pub mod places;
pub mod replace;
mod routes;
pub mod scan;
pub mod scrape;
pub mod search;
pub mod services;
mod discogs;
pub mod tmdb;
pub mod tidy;
pub mod types;
pub mod fields;
pub mod friends;
pub mod outside;
mod jellyfin;
pub mod extensions;
pub mod spines;
mod mastodon;
pub mod site;
pub mod tags;
pub mod attachments;
mod comicvine;
pub mod whole;
pub mod words;
mod print;
pub mod markdown;
pub mod diary;
pub mod reading;
pub mod readers;
mod near;

use serde_json::{json, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Mutex, MutexGuard}};

/// `msg` is an Italian source string: the interface translates it, as Pinakes does with `__()`.
#[derive(Debug)]
pub struct Error {
    pub status: u16,
    pub msg: String,
    pub data: Value,
}
pub type Res<T> = Result<T, Error>;

impl Error {
    pub fn new(status: u16, msg: &str) -> Self {
        Error { status, msg: msg.into(), data: Value::Null }
    }
    pub fn with(mut self, data: Value) -> Self {
        self.data = data;
        self
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.msg)
    }
}
impl std::error::Error for Error {}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Error::new(404, "Elemento non trovato."),
            e => Error::new(500, "Errore del database.").with(json!({ "detail": e.to_string() })),
        }
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::new(500, "Errore di lettura o scrittura su disco.").with(json!({ "detail": e.to_string() }))
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::new(400, "Dati non validi.").with(json!({ "detail": e.to_string() }))
    }
}

pub struct Req {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Req {
    /// `target` is "/api/books?q=eco".
    pub fn new(method: &str, target: &str, body: Vec<u8>) -> Self {
        let (path, q) = target.split_once('?').unwrap_or((target, ""));
        let query = url::form_urlencoded::parse(q.as_bytes()).into_owned().collect();
        Req { method: method.to_uppercase(), path: path.into(), query, body }
    }
    /// The pieces of the address after "/api/": the only reading of it there is, for who refuses and for who answers.
    /// None when it is written in any other way than the plain one: an empty piece, a point in front, a character in code.
    pub fn parts(&self) -> Option<Vec<&str>> {
        let p: Vec<&str> = self.path.strip_prefix("/api/")?.split('/').collect();
        p.iter().all(|x| !x.is_empty() && !x.starts_with('.') && !x.contains(['%', '\\', ';'])).then_some(p)
    }
    pub fn q(&self, k: &str) -> &str {
        self.query.get(k).map(|s| s.trim()).unwrap_or("")
    }
    pub fn json(&self) -> Res<Value> {
        if self.body.is_empty() { Ok(json!({})) } else { Ok(serde_json::from_slice(&self.body)?) }
    }
}

pub enum Reply {
    Json(u16, Value),
    File { name: String, mime: String, bytes: Vec<u8> },
}

pub struct App {
    pub(crate) dir: PathBuf,
    db: Mutex<rusqlite::Connection>,
    /// Whose eyes the connection has: changed only by who holds it.
    eyes: Mutex<readers::Who>,
    /// One whole copy or restore at a time: they share their temporary files.
    files: Mutex<()>,
    /// The day whose first change has already been seen.
    day: Mutex<Option<chrono::NaiveDate>>,
    pub(crate) web: std::sync::Arc<dyn scrape::Fetch>,
    pub(crate) home: home::Home,
}

impl App {
    pub fn open(dir: &Path) -> Res<App> {
        // Tests replay recorded catalogue answers; the shipped app never sets this variable.
        let web: Box<dyn scrape::Fetch> = match std::env::var_os("PINAKES_FIXTURES") {
            Some(d) => Box::new(scrape::Recorded(d.into())),
            // for whoever writes the tests: keeps what the catalogues really answer
            None => match std::env::var_os("PINAKES_RECORD") {
                Some(d) => Box::new(scrape::Recording(Box::new(scrape::Web::new()), d.into())),
                None => Box::new(scrape::Web::new()),
            },
        };
        Self::with(dir, web)
    }
    pub fn with(dir: &Path, web: Box<dyn scrape::Fetch>) -> Res<App> {
        std::fs::create_dir_all(dir.join("copertine"))?;
        let db = db::open(&dir.join("biblioteca.db"))?;
        Ok(App { dir: dir.into(), db: Mutex::new(db), eyes: Mutex::new(readers::ALL), files: Mutex::new(()), day: Mutex::new(None), web: web.into(), home: home::Home::default() })
    }
    pub fn db(&self) -> MutexGuard<'_, rusqlite::Connection> {
        let c = self.db.lock().unwrap_or_else(|p| p.into_inner());
        let mut eyes = self.eyes.lock().unwrap_or_else(|p| p.into_inner());
        // better no answer than the library as somebody else sees it
        let who = readers::wanted(&c).expect("who is asking");
        if *eyes != who {
            readers::see(&c, who).expect("the library as this person sees it");
            *eyes = who;
        }
        c
    }
    pub(crate) fn files(&self) -> MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn log(&self, text: &str) {
        log(&self.dir, text);
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// The first change of a day finds a copy of the library as it was before it.
    fn first_of_the_day(&self) {
        let today = chrono::Local::now().date_naive();
        let mut day = self.day.lock().unwrap_or_else(|p| p.into_inner());
        if *day == Some(today) { return; }
        *day = Some(today);
        // without room for a copy one can still note who has a book
        if let Err(e) = copies::make(self, &self.db(), "giornaliera") {
            self.log(&format!("no copy of the day: {} {}", e.msg, e.data));
        }
    }
    /// What is asked at the computer of the library, by whoever said they are sitting there.
    pub fn handle(&self, r: Req) -> Reply {
        // a picture is the same for everybody, and does not wait for whoever is using the library
        let who = if r.path.contains("/covers/") { readers::OWNER } else { readers::here(self) };
        self.handle_as(who, r)
    }
    pub(crate) fn handle_as(&self, who: readers::Who, r: Req) -> Reply {
        let _eyes = readers::As::new(who);
        let run = || {
            if r.method != "GET" && r.path != "/api/scan" && !r.path.starts_with("/api/net") { self.first_of_the_day(); }
            routes::route(self, &r)
        };
        let e = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            Ok(Ok(x)) => return x,
            Ok(Err(e)) => e,
            Err(p) => {
                let p = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                Error::new(500, "Errore imprevisto. I dettagli sono nel registro, nella cartella dei dati.").with(json!({ "detail": p }))
            }
        };
        // the address without its question: a key or a title may be in it
        if e.status == 500 { self.log(&format!("{} {}: {} {}", r.method, r.path, e.msg, e.data["detail"])); }
        Reply::Json(e.status, json!({ "error": e.msg, "data": e.data }))
    }
}

/// Adds a line to the log in the folder of the data. It never leaves the computer.
pub fn log(dir: &Path, text: &str) {
    use std::io::Write;
    let f = dir.join("pinakes.log");
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 1024 * 1024) { let _ = std::fs::rename(&f, dir.join("pinakes.log.1")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = writeln!(f, "{} {} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), text.replace('\n', " "));
    }
}
