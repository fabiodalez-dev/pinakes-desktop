//! Calibre, when it is installed on this computer: it turns a file into another kind, and corrects an EPUB in a window of its
//! own. It does not come with this program and is not looked for on the network. A file is given to it as a copy or only to be read.
use crate::{db, digital::{self, gone, From}, ebook, rewrite, App, Error, Req, Res};
use serde_json::{json, Value};
use std::{io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicU8, Ordering}, Arc, Mutex, MutexGuard}, time::{Duration, Instant}};

pub const PLACE: &str = "calibre_programma";
/// What a file can become: what is read here or on the devices people have.
pub const INTO: [&str; 5] = ["epub", "azw3", "mobi", "pdf", "fb2"];
/// A very long book takes some minutes; one that takes this long will never end.
const LONG: Duration = Duration::from_secs(45 * 60);
const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// What is being converted: one thing at a time, because each takes a whole processor.
#[derive(Default)]
pub struct Work { one: Mutex<()>, pub id: Mutex<Option<(i64, String)>>, percent: AtomicU8, stop: AtomicBool }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }

/// Where Calibre puts itself when nobody says otherwise.
fn usual() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") { return vec!["/Applications/calibre.app/Contents/MacOS".into(), home.join("Applications/calibre.app/Contents/MacOS")]; }
    if cfg!(windows) { return ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|p| PathBuf::from(p).join("Calibre2")).collect(); }
    vec!["/usr/bin".into(), "/usr/local/bin".into(), "/opt/calibre".into(), home.join("calibre-bin/calibre")]
}
/// The folder of the programs of Calibre in what somebody chose: the application, its folder, or one of its programs.
fn within(p: &Path) -> Option<PathBuf> {
    [p.to_path_buf(), p.join("Contents/MacOS"), p.join("calibre.app/Contents/MacOS"), p.parent()?.to_path_buf()].into_iter().find(|d| d.join(format!("ebook-convert{EXE}")).is_file())
}
pub fn found(app: &App) -> Res<Option<PathBuf>> {
    let own = db::setting(&app.db(), PLACE)?.map(PathBuf::from);
    // the tests say where to look, or they would find the one of who runs them
    let list = own.into_iter().chain(match std::env::var_os("PINAKES_CALIBRE") { Some(p) => vec![p.into()], None => usual() });
    Ok(list.into_iter().find(|d| d.is_absolute() && d.join(format!("ebook-convert{EXE}")).is_file()))
}
fn tool(app: &App, name: &str) -> Res<PathBuf> {
    found(app)?.map(|d| d.join(format!("{name}{EXE}"))).filter(|p| p.is_file()).ok_or_else(|| Error::new(409, "Calibre non è stato trovato su questo computer. Installalo o indica dove si trova."))
}
fn state(app: &App) -> Res<Value> {
    let (d, own) = (found(app)?, db::setting(&app.db(), PLACE)?);
    let w = lock(&app.work.id).clone();
    Ok(json!({ "trovato": d.is_some(), "percorso": d, "scelto": own.is_some(), "editor": d.as_ref().is_some_and(|d| d.join(format!("ebook-edit{EXE}")).is_file()), "formati": INTO,
        "lavoro": w.map(|(id, k)| json!({ "id": id, "formato": k, "percento": app.work.percent.load(Ordering::Relaxed) })) }))
}
fn choose(app: &App, p: &str) -> Res<Value> {
    if p.is_empty() { db::set_setting(&app.db(), PLACE, "")?; return state(app); }
    let bad = || Error::new(422, "In questa posizione non c’è Calibre.").with(json!({ "field": "percorso" }));
    let dir = Some(Path::new(p)).filter(|p| p.is_absolute()).and_then(within).and_then(|d| digital::real(&d).ok()).ok_or_else(bad)?;
    // nothing that came into the library is ever run
    if digital::real(&app.dir).is_ok_and(|a| dir.starts_with(a)) { return Err(bad()); }
    let (ok, said) = run(quiet(&dir.join(format!("ebook-convert{EXE}"))).arg("--version"), Duration::from_secs(60), &Arc::default())?;
    if !ok || !said.to_lowercase().contains("calibre") { return Err(bad()); }
    db::set_setting(&app.db(), PLACE, dir.to_str().ok_or_else(bad)?)?;
    state(app)
}
fn quiet(p: &Path) -> Command {
    let mut c = Command::new(p);
    c.stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}
/// Runs a program to its end, or until it takes too long or somebody stops it. Gives how it went and the last things it said.
fn run(c: &mut Command, most: Duration, w: &Arc<Work>) -> Res<(bool, String)> {
    let mut child: Child = c.stdout(Stdio::piped()).spawn().map_err(|_| Error::new(422, "Calibre non si avvia."))?;
    let (mut out, start) = (child.stdout.take().unwrap(), Instant::now());
    let ((tell, said), told) = (std::sync::mpsc::channel(), w.clone());
    // not waited for beyond a moment: what a stopped program had started may keep its voice open
    std::thread::spawn(move || {
        let (mut all, mut b) = (String::new(), [0; 4096]);
        while let Ok(n @ 1..) = out.read(&mut b) {
            all.push_str(&String::from_utf8_lossy(&b[..n]));
            if let Some(n) = re!(r"(?m)^(\d{1,3})% ").captures_iter(&all).last().and_then(|m| m[1].parse().ok()) { told.percent.store(u8::min(n, 100), Ordering::Relaxed); }
            if all.len() > 8000 { let at = (all.len() - 4000..all.len()).find(|i| all.is_char_boundary(*i)).unwrap_or(0); all.drain(..at); }
        }
        let _ = tell.send(all);
    });
    let done = loop {
        match child.try_wait() { Ok(Some(x)) => break x.success(), Err(_) => break false, Ok(None) => {} }
        if w.stop.load(Ordering::Relaxed) || start.elapsed() > most { let _ = child.kill(); let _ = child.wait(); break false; }
        std::thread::sleep(Duration::from_millis(60));
    };
    Ok((done, said.recv_timeout(Duration::from_secs(2)).unwrap_or_default()))
}

/// Makes of a file another kind of file, which goes with the same item. The first stays as it is.
pub fn convert(app: &App, id: i64, into: &str) -> Res<Value> {
    let f = digital::one(&app.db(), id)?;
    let kind = ebook::FORMATS.iter().map(|k| k.0).find(|k| f["formato"] == *k).unwrap_or("");
    if !INTO.contains(&into) || into == kind || kind.is_empty() || ebook::heard(kind) { return Err(Error::new(422, "Questo file non può essere convertito in questo formato.")); }
    if f["protetto"] == 1 { return Err(crate::reader::locked()); }
    let (from, with) = (digital::there(app, &f)?, tool(app, "ebook-convert")?);
    let w = &app.work;
    let _one = match w.one.try_lock() { Ok(g) => g, Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(), Err(_) => return Err(Error::new(409, "Un’altra conversione è in corso.")) };
    *lock(&w.id) = Some((id, into.into()));
    w.percent.store(0, Ordering::Relaxed); w.stop.store(false, Ordering::Relaxed);
    // the program chooses what to do from the ending of a name: it is given a copy, under a name written here, because the name
    // of a linked file is of whoever made it and `kind` only comes from a list
    let (to, copy) = (digital::folder(app).join(format!("converte-{id}.{into}")), digital::folder(app).join(format!("converte-{id}-in.{kind}")));
    let away = || for p in [&to, &copy] { let _ = std::fs::remove_file(p); };
    away();
    let done = (|| {
        digital::room(&digital::folder(app), std::fs::metadata(&from)?.len().saturating_mul(2))?;
        std::fs::copy(&from, &copy)?;
        if ebook::kind(&copy, &format!("x.{kind}"))? != kind { return Err(Error::new(422, "Il contenuto del file non corrisponde più al suo formato.")); }
        let (ok, said) = run(quiet(&with).arg(&copy).arg(&to), LONG, w)?;
        if w.stop.load(Ordering::Relaxed) { return Err(Error::new(409, "Conversione interrotta.")); }
        if !ok || !to.is_file() { app.log(&format!("ebook-convert: {}", said.chars().rev().take(1500).collect::<String>().chars().rev().collect::<String>())); return Err(Error::new(422, "Calibre non è riuscito a convertire questo file.")); }
        let name = f["nome"].as_str().unwrap_or("");
        let name = format!("{}.{into}", name.rsplit_once('.').map_or(name, |n| n.0));
        let seen = digital::look(&to, &name)?;
        digital::add(app, f["libro_id"].as_i64().unwrap_or(0), &name, From::Take(&to), &seen)
    })();
    away();
    *lock(&w.id) = None;
    done
}

// ---- the editor -------------------------------------------------------------------

/// The copy the editor works on. The file of the library changes only when somebody takes it back.
pub fn bench(app: &App, id: i64) -> PathBuf { digital::folder(app).join(format!("modifica-{id}.epub")) }
/// Beside it, what the file was when it was given to the editor, and what the library had then: a correction made here in the
/// meantime is not lost under the copy.
fn born(app: &App, id: i64) -> PathBuf { digital::folder(app).join(format!("modifica-{id}.da")) }
fn editor(app: &App, m: &str, id: i64) -> Res<Value> {
    let f = digital::one(&app.db(), id)?;
    let (at, note) = (bench(app, id), born(app, id));
    let now = f["impronta"].as_str().unwrap_or("");
    let was = std::fs::read_to_string(&note).unwrap_or_default();
    let (copied, had) = was.split_once('\n').unwrap_or((now, now));
    match m {
        "POST" => {
            if f["formato"] != "epub" { return Err(Error::new(422, "Solo gli EPUB possono essere modificati.")); }
            if f["protetto"] == 1 { return Err(crate::reader::locked()); }
            let (with, from) = (tool(app, "ebook-edit")?, digital::there(app, &f)?);
            // one already begun is opened again as it was left
            // begun on a file that has changed since, and never touched: it is made again
            let stale = at.exists() && had != now && digital::print_of(&at).is_ok_and(|p| p.0 == copied);
            if !at.exists() || stale {
                digital::room(&digital::folder(app), std::fs::metadata(&from)?.len())?;
                std::fs::copy(&from, &at)?;
                std::fs::write(&note, format!("{}\n{now}", digital::print_of(&at)?.0))?;
            }
            // left open since another day, or put there by somebody: it is still a book, or it is not opened
            if ebook::kind(&at, "x.epub").ok() != Some("epub") { return Err(Error::new(422, "Il file è illeggibile o danneggiato.")); }
            let mut child = quiet(&with).arg(&at).spawn().map_err(|_| Error::new(422, "Calibre non si avvia."))?;
            std::thread::spawn(move || child.wait());
        }
        "PUT" => {
            if !at.is_file() { return Err(gone()); }
            if digital::print_of(&at)?.0 == copied { return Err(Error::new(409, "Il file non è stato ancora modificato: salvalo in Calibre e riprova.")); }
            if had != now { return Err(Error::new(409, "Nel frattempo il file è cambiato nella biblioteca. In Calibre salva la copia con un altro nome, poi scarta questa: quella salvata si può aggiungere come file nuovo.")); }
            let e = ebook::Epub::open(&at)?;
            if e.locked || e.spine.is_empty() { return Err(Error::new(422, "Il file è illeggibile o danneggiato.")); }
            drop(e);
            rewrite::adopt(app, &f, |to| Ok(std::fs::rename(&at, to)?))?;
            let _ = std::fs::remove_file(&note);
            crate::edit::realign(app, id);
        }
        _ => { if at.exists() { std::fs::remove_file(&at)?; } let _ = std::fs::remove_file(&note); }
    }
    Ok(json!({}))
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Value> {
    let num = |s: &str| s.parse::<i64>().map_err(|_| gone());
    match (m, p) {
        ("GET", ["program"]) => state(app),
        ("PUT", ["program"]) => choose(app, r.json()?["percorso"].as_str().unwrap_or("").trim()),
        ("POST", ["digital", id, "convert"]) => convert(app, num(id)?, r.json()?["formato"].as_str().unwrap_or("")),
        ("DELETE", ["digital", id, "convert"]) => { let id = num(id)?; if lock(&app.work.id).as_ref().is_some_and(|w| w.0 == id) { app.work.stop.store(true, Ordering::Relaxed); } Ok(json!({})) }
        ("POST" | "PUT" | "DELETE", ["digital", id, "editor"]) => editor(app, m, num(id)?),
        _ => Err(gone()),
    }
}
