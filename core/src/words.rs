//! The words the library itself writes in what leaves it to be read: the same translations as the interface.
use crate::{db, Res};
use rusqlite::Connection;
use std::collections::HashMap;

pub struct Words { pub lang: String, all: HashMap<String, String> }

impl Words {
    pub fn of(c: &Connection) -> Res<Self> {
        let lang = db::setting(c, "lingua")?.unwrap_or_else(|| "it".into());
        let all = match lang.as_str() { "en" => include_str!("../../ui/i18n/en.json"), "fr" => include_str!("../../ui/i18n/fr.json"), "de" => include_str!("../../ui/i18n/de.json"), "da" => include_str!("../../ui/i18n/da.json"), _ => "{}" };
        Ok(Words { all: serde_json::from_str(all)?, lang })
    }
    /// The Italian word in the language of the interface. `e2e/i18n.test.mjs` looks for `say(…)`.
    pub fn say(&self, it: &str) -> String { self.all.get(it).cloned().unwrap_or_else(|| it.into()) }
    pub fn money(&self, n: f64) -> String {
        let (thousand, cent) = match self.lang.as_str() { "en" => (",", "."), "fr" => ("\u{a0}", ","), _ => (".", ",") };
        let s = format!("{:.2}", n.abs());
        let (whole, rest) = s.split_once('.').unwrap_or((&s, "00"));
        let mut out = String::new();
        for (i, d) in whole.chars().enumerate() { if i > 0 && (whole.len() - i) % 3 == 0 { out.push_str(thousand); } out.push(d); }
        format!("{}{out}{cent}{rest}", if n < 0.0 { "-" } else { "" })
    }
    /// A day as it is written here; what is not a whole date stays as it is.
    pub fn day(&self, d: &str) -> String {
        let p: Vec<&str> = d.split('-').collect();
        match (&p[..], self.lang.as_str()) { ([y, m, d], "it" | "fr") => format!("{d}/{m}/{y}"), ([y, m, d], "de" | "da") => format!("{d}.{m}.{y}"), _ => d.into() }
    }
}
