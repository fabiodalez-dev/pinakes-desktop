//! The words the library itself writes in what leaves it to be read: the same translations as the interface.
use crate::{db, Res};
use rusqlite::Connection;
use std::collections::HashMap;

/// The languages of the program, by their own names. The interface has the same list in `lib.js`, and a file for each in `ui/i18n`.
pub const LANGS: [&str; 9] = ["it", "en", "fr", "es", "de", "ar", "zh", "ca", "da"];
/// The sentences in a language: what is not in the file stays in Italian, the language they are written in.
pub fn sheet(lang: &str) -> &'static str {
    match lang {
        "en" => include_str!("../../ui/i18n/en.json"), "fr" => include_str!("../../ui/i18n/fr.json"), "de" => include_str!("../../ui/i18n/de.json"),
        "es" => include_str!("../../ui/i18n/es.json"), "ca" => include_str!("../../ui/i18n/ca.json"), "da" => include_str!("../../ui/i18n/da.json"),
        "ar" => include_str!("../../ui/i18n/ar.json"), "zh" => include_str!("../../ui/i18n/zh.json"), _ => "{}",
    }
}

pub struct Words { pub lang: String, all: HashMap<String, String> }

impl Words {
    pub fn of(c: &Connection) -> Res<Self> {
        let lang = db::setting(c, "lingua")?.unwrap_or_else(|| "it".into());
        // a library that comes from a computer with one more language: here it is read in English
        let lang = if crate::extensions::language(c, &lang)? { lang } else { "en".into() };
        let all = if LANGS.contains(&lang.as_str()) { serde_json::from_str(sheet(&lang))? } else { crate::extensions::sentences(c, &lang)? };
        Ok(Words { all, lang })
    }
    /// The Italian word in the language of the interface. `e2e/i18n.test.mjs` looks for `say(…)`.
    pub fn say(&self, it: &str) -> String { self.all.get(it).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| it.into()) }
    /// The same in the name of a file: a translation is never a path.
    pub fn file(&self, it: &str) -> String { Some(crate::markdown::safe(&self.say(it))).filter(|s| !s.is_empty()).unwrap_or_else(|| it.into()) }
    /// The language of a page made here, and the side it is read from.
    pub fn html(&self) -> String {
        let right = ["ar", "he", "fa", "ur", "yi", "ps", "sd", "ug", "dv", "ckb"].contains(&self.lang.split('-').next().unwrap_or(""));
        format!("lang=\"{}\"{}", html_escape::encode_quoted_attribute(&self.lang), if right { " dir=\"rtl\"" } else { "" })
    }
    pub fn money(&self, n: f64) -> String {
        let (thousand, cent) = match self.lang.as_str() { "en" | "zh" | "ar" => (",", "."), "fr" => ("\u{a0}", ","), _ => (".", ",") };
        let s = format!("{:.2}", n.abs());
        let (whole, rest) = s.split_once('.').unwrap_or((&s, "00"));
        let mut out = String::new();
        for (i, d) in whole.chars().enumerate() { if i > 0 && (whole.len() - i) % 3 == 0 { out.push_str(thousand); } out.push(d); }
        format!("{}{out}{cent}{rest}", if n < 0.0 { "-" } else { "" })
    }
    /// A day as it is written here; what is not a whole date stays as it is.
    pub fn day(&self, d: &str) -> String {
        let p: Vec<&str> = d.split('-').collect();
        match (&p[..], self.lang.as_str()) { ([y, m, d], "it" | "fr" | "es" | "ca" | "ar") => format!("{d}/{m}/{y}"), ([y, m, d], "zh") => format!("{y}年{m}月{d}日"), ([y, m, d], "de" | "da") => format!("{d}.{m}.{y}"), _ => d.into() }
    }
}
