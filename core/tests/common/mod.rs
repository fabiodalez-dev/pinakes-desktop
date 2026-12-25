#![allow(dead_code)]
use pinakes_core::{scrape::Recorded, App, Reply, Req};
use serde_json::Value;
use std::{path::PathBuf, sync::atomic::{AtomicU32, Ordering}};

static N: AtomicU32 = AtomicU32::new(0);

/// A library in a folder of its own, with the recorded catalogues; the folder goes at the end.
pub struct Lib(pub App, pub PathBuf);

impl Drop for Lib {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

pub fn lib() -> Lib {
    let d = std::env::temp_dir().join(format!("pinakes-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(App::with(&d, Box::new(Recorded(fixtures()))).unwrap(), d);
    l.put("/api/settings", serde_json::json!({ "lingua": "it" }));
    l
}

impl Lib {
    pub fn call(&self, m: &str, p: &str, b: Value) -> (u16, Value) {
        match self.0.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) {
            Reply::Json(s, v) => (s, v),
            _ => panic!("{p} answered with a file"),
        }
    }
    fn good(&self, m: &str, p: &str, b: Value) -> Value {
        let (s, v) = self.call(m, p, b);
        assert!(s < 300, "{m} {p}: {s} {v}");
        v
    }
    pub fn get(&self, p: &str) -> Value { self.good("GET", p, Value::Null) }
    pub fn post(&self, p: &str, b: Value) -> Value { self.good("POST", p, b) }
    pub fn put(&self, p: &str, b: Value) -> Value { self.good("PUT", p, b) }
    pub fn del(&self, p: &str) -> Value { self.good("DELETE", p, Value::Null) }
    /// Expects a refusal and gives its status and message.
    pub fn no(&self, m: &str, p: &str, b: Value) -> (u16, String) {
        let (s, v) = self.call(m, p, b);
        assert!(s >= 400, "{m} {p} should have been refused: {v}");
        (s, v["error"].as_str().unwrap().into())
    }
    pub fn send(&self, p: &str, b: &[u8]) -> (u16, Value) {
        match self.0.handle(Req::new("POST", p, b.to_vec())) {
            Reply::Json(s, v) => (s, v),
            _ => panic!(),
        }
    }
    pub fn file(&self, p: &str) -> Vec<u8> {
        match self.0.handle(Req::new("GET", p, vec![])) {
            Reply::File { bytes, .. } => bytes,
            Reply::Disk { path, .. } => std::fs::read(path).unwrap(),
            Reply::Json(s, v) => panic!("{p}: {s} {v}"),
        }
    }
    pub fn titles(&self, p: &str) -> Vec<String> {
        self.get(p)["items"].as_array().unwrap().iter().map(|b| b["titolo"].as_str().unwrap().to_string()).collect()
    }
    pub fn book(&self, b: Value) -> i64 { self.post("/api/books", b)["id"].as_i64().unwrap() }
}

/// The smallest PNG a browser shows.
pub const PNG: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
