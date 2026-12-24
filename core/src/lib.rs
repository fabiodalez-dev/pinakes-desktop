//! Pinakes Desktop core: a personal library in one SQLite file.
#[macro_use]
pub mod text;
pub mod catalog;
pub mod db;
pub mod dewey;
pub mod exchange;
pub mod isbn;
pub mod items;
pub mod labels;
pub mod lang;
pub mod media;
pub mod names;
mod routes;
pub mod scrape;
pub mod search;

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
    pub(crate) web: Box<dyn scrape::Fetch>,
}

impl App {
    pub fn open(dir: &Path) -> Res<App> {
        // Tests replay recorded catalogue answers; the shipped app never sets this variable.
        let web: Box<dyn scrape::Fetch> = match std::env::var_os("PINAKES_FIXTURES") {
            Some(d) => Box::new(scrape::Recorded(d.into())),
            None => Box::new(scrape::Web::new()),
        };
        Self::with(dir, web)
    }
    pub fn with(dir: &Path, web: Box<dyn scrape::Fetch>) -> Res<App> {
        std::fs::create_dir_all(dir.join("copertine"))?;
        let db = db::open(&dir.join("biblioteca.db"))?;
        Ok(App { dir: dir.into(), db: Mutex::new(db), web })
    }
    pub fn db(&self) -> MutexGuard<'_, rusqlite::Connection> {
        self.db.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn handle(&self, r: Req) -> Reply {
        match routes::route(self, &r) {
            Ok(x) => x,
            Err(e) => Reply::Json(e.status, json!({ "error": e.msg, "data": e.data })),
        }
    }
}
