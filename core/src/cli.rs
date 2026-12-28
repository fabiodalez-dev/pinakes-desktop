//! The library from a terminal: looking for an item, adding one, taking everything out. The same library file and the
//! same rules as the window, which may be open at the same time. The words of the commands are in English, as the API's.
use crate::{catalog, App, Error, Reply, Req, Res};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const HELP: &str = "Pinakes Desktop, from the command line

  pinakes-desktop search WORDS [--json]
      Items with these words in the title, authors, publisher or description.
  pinakes-desktop add CODE
      Looks the ISBN or the barcode up in the online catalogues and adds what is found.
  pinakes-desktop add --title TITLE [--author NAME]... [--year YEAR] [--type KIND]
      Adds an item without asking any catalogue.
  pinakes-desktop export FILE [--format csv|librarything|json]
      Writes the whole library to a file. With - it goes to the standard output.
  pinakes-desktop unlock
      Takes away the password that locks the window, for who forgot it. A copy of the
      library is made first, and its name is written. Close Pinakes Desktop before.

The lock of the window does not stand before these commands: who has a terminal of
this computer has the file of the library, which is not encrypted.

The library is the one of the program, or the folder in PINAKES_DATA_DIR.
";
const COMMANDS: [&str; 8] = ["search", "add", "export", "unlock", "help", "--help", "-h", "--version"];

/// Whether these words are for here. Without any, or with others the system may add, the window opens as always.
pub fn meant(args: &[String]) -> bool { args.first().is_some_and(|a| COMMANDS.contains(&a.as_str())) }

/// Where the program keeps its data, as Tauri works it out.
pub fn folder(id: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(d) = var("PINAKES_DATA_DIR") { return Some(d); }
    let base = if cfg!(windows) { var("APPDATA") } else if cfg!(target_os = "macos") { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))) };
    base.map(|b| b.join(id))
}

fn ask(app: &App, m: &str, path: &str, b: Value) -> Res<Reply> {
    // a terminal of this computer is not the window: the lock is not before it (lock.rs)
    match app.own(Req::new(m, path, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) {
        Reply::Json(s, v) if s >= 400 => Err(Error::new(s, v["error"].as_str().unwrap_or("")).with(v["data"].clone())),
        r => Ok(r),
    }
}
fn get(app: &App, path: &str) -> Res<Value> { match ask(app, "GET", path, Value::Null)? { Reply::Json(_, v) => Ok(v), _ => Ok(Value::Null) } }
fn code(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }
/// For a terminal: whatever would be an order to it becomes a space, and only the lines and the columns stay.
pub fn plain(s: &str) -> String { s.chars().map(|c| if c.is_control() && c != '\n' && c != '\t' { ' ' } else { c }).collect() }
/// The same words as JSON: serde leaves DEL and C1 as they are, here they are written in code.
fn coded(s: String) -> String { if s.chars().any(|c| c.is_control() && c != '\n') { s.chars().map(|c| if c.is_control() && c != '\n' { format!("\\u{:04x}", c as u32) } else { c.into() }).collect() } else { s } }
/// One item on a line: number, title, authors, year, place.
fn line(b: &Value) -> String {
    let s = |k: &str| match &b[k] { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() };
    let who = b["autori"].as_array().map(|a| a.iter().filter_map(|a| a["nome"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    [s("id"), s("titolo"), who, s("anno_pubblicazione"), s("posizione")].iter().map(|x| x.replace(char::is_control, " ")).collect::<Vec<_>>().join("\t")
}

/// What to write on the output, or what went wrong. A file is written only where the person says.
pub fn run(app: &App, args: &[String]) -> Res<Vec<u8>> {
    let wrong = || Error::new(400, "Comando non valido. L’elenco dei comandi si ottiene con help.");
    let (mut words, mut opts): (Vec<&str>, Vec<(&str, &str)>) = (vec![], vec![]);
    let mut it = args.iter().skip(1).map(String::as_str);
    while let Some(a) = it.next() {
        match a {
            "--json" => opts.push((a, "")),
            "--title" | "--author" | "--year" | "--type" | "--format" => opts.push((a, it.next().ok_or_else(wrong)?)),
            _ if a.starts_with("--") => return Err(wrong()),
            _ => words.push(a),
        }
    }
    let opt = |k: &str| opts.iter().find(|o| o.0 == k).map(|o| o.1);
    let only = |l: &[&str]| if opts.iter().all(|o| l.contains(&o.0)) { Ok(()) } else { Err(wrong()) };
    match args.first().map(String::as_str) {
        Some("search") if !words.is_empty() => {
            only(&["--json"])?;
            let (mut all, mut page) = (vec![], 1);
            loop {
                let v = get(app, &format!("/api/books?per=200&sort=titolo&page={page}&q={}", code(&words.join(" "))))?;
                let n = v["items"].as_array().map_or(0, Vec::len);
                all.extend(v["items"].as_array().into_iter().flatten().cloned());
                if n < 200 { break; }
                page += 1;
            }
            Ok(if opt("--json").is_some() { coded(serde_json::to_string_pretty(&all)?) + "\n" } else { all.iter().map(|b| line(b) + "\n").collect() }.into_bytes())
        }
        Some("add") => {
            let b = if let Some(t) = opt("--title").filter(|_| words.is_empty()) {
                only(&["--title", "--author", "--year", "--type"])?;
                let mut b = json!({ "titolo": t, "autori": opts.iter().filter(|o| o.0 == "--author").map(|o| json!({ "nome": o.1 })).collect::<Vec<_>>() });
                if let Some(y) = opt("--year") { b["anno_pubblicazione"] = json!(y); }
                if let Some(k) = opt("--type") { b["tipo_media"] = json!(k); }
                b
            } else {
                only(&[])?;
                let [c] = words[..] else { return Err(wrong()) };
                let v = get(app, &format!("/api/lookup?isbn={}", code(c)))?;
                if v["libro"]["titolo"].as_str().is_none_or(str::is_empty) { return Err(Error::new(404, "Nessun catalogo conosce questo codice.")); }
                v["libro"].clone()
            };
            match ask(app, "POST", "/api/books", b)? { Reply::Json(_, v) => Ok((line(&v) + "\n").into_bytes()), _ => Err(wrong()) }
        }
        Some("export") => {
            only(&["--format"])?;
            let [to] = words[..] else { return Err(wrong()) };
            let from = match opt("--format").unwrap_or("csv") { "csv" => "/api/export?formato=completo", "librarything" => "/api/export?formato=librarything", "json" => "/api/export/json", _ => return Err(wrong()) };
            let bytes = match ask(app, "GET", from, Value::Null)? { Reply::File { bytes, .. } => bytes, Reply::Disk { path, .. } => std::fs::read(path)?, Reply::Json(_, v) => serde_json::to_vec(&v)? };
            if to == "-" { return Ok(bytes); }
            std::fs::write(to, bytes)?;
            Ok(format!("{}\t{}\n", plain(to).replace(['\n', '\t'], " "), catalog::today()).into_bytes())
        }
        // the way out for who forgot the password of the window
        Some("unlock") => {
            only(&[])?;
            if !words.is_empty() { return Err(wrong()); }
            Ok(format!("{}\n", crate::lock::forget(app)?.unwrap_or_default()).into_bytes())
        }
        _ => Err(wrong()),
    }
}
