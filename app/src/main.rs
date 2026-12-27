#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop shell. The interface talks to the library through Tauri commands, and covers are read
//! through a private protocol: no network port is open, unless the person opens the library at home (core/src/home.rs).
use pinakes_core::{copies, App, Error, Reply, Req};
use serde_json::{json, Value};
use std::{io::Write, sync::Arc};
use tauri::{ipc::{InvokeBody, Request}, http, window::Color, Manager, State, Theme};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

mod updates;

type Lib<'a> = State<'a, Arc<App>>;

fn answer(r: Reply) -> Value {
    match r {
        Reply::Json(status, body) => json!({ "status": status, "body": body }),
        _ => json!({ "status": 400, "body": { "error": "file" } }),
    }
}

#[tauri::command(async)]
fn api(lib: Lib<'_>, method: String, path: String, body: Option<Value>) -> Value {
    let body = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
    answer(lib.handle(Req::new(&method, &path, body)))
}

/// Raw bytes from the interface (imports, covers, backups).
#[tauri::command(async)]
fn upload(lib: Lib<'_>, request: Request<'_>) -> Result<Value, String> {
    let path = request.headers().get("x-path").and_then(|v| v.to_str().ok()).ok_or("path")?.to_string();
    let body = match request.body() {
        InvokeBody::Raw(b) => b.clone(),
        InvokeBody::Json(v) => serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
    };
    Ok(answer(lib.handle(Req::new("POST", &path, body))))
}

/// Writes an export where the person chooses. Returns the path, or null when cancelled.
#[tauri::command(async)]
fn save(app: tauri::AppHandle, lib: Lib<'_>, path: String) -> Result<Option<String>, String> {
    match lib.handle(Req::new("GET", &path, vec![])) {
        Reply::File { name, bytes, .. } => {
            let Some(dest) = app.dialog().file().set_file_name(&name).blocking_save_file() else { return Ok(None) };
            let dest = dest.into_path().map_err(|e| e.to_string())?;
            std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
            Ok(Some(dest.display().to_string()))
        }
        Reply::Disk { name, path, .. } => {
            let Some(dest) = app.dialog().file().set_file_name(&name).blocking_save_file() else { return Ok(None) };
            let dest = dest.into_path().map_err(|e| e.to_string())?;
            // a file saved over itself would be emptied
            if dest.canonicalize().ok() != path.canonicalize().ok() { std::fs::copy(&path, &dest).map_err(|e| e.to_string())?; }
            Ok(Some(dest.display().to_string()))
        }
        Reply::Json(_, v) => Err(v["error"].as_str().unwrap_or("export").to_string()),
    }
}

/// Writes a picture the page has drawn where the person chooses. Null when cancelled.
#[tauri::command(async)]
fn save_picture(app: tauri::AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let InvokeBody::Raw(bytes) = request.body() else { return Err("png".into()) };
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("png".into()); }
    // the name comes in percent, because a header holds no accents; the window of the system asks where, and shows it
    let name = request.headers().get("x-name").and_then(|v| v.to_str().ok()).map(percent_decode).unwrap_or_default();
    let name: String = name.chars().filter(|c| !c.is_control() && !"/\\:*?\"<>|".contains(*c)).take(90).collect();
    let Some(dest) = app.dialog().file().set_file_name(if name.is_empty() { "pinakes.png" } else { &name }).add_filter("PNG", &["png"]).blocking_save_file() else { return Ok(None) };
    let dest = dest.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(Some(dest.display().to_string()))
}
fn percent_decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(n)) => { out.push(n); i += 3; }
            (n, _) => { out.push(n); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Writes the whole library where the person chooses, straight to the disk. Null when cancelled.
#[tauri::command(async)]
fn backup(app: tauri::AppHandle, lib: Lib<'_>) -> Result<Option<String>, Value> {
    let name = format!("pinakes-backup-{}.zip", pinakes_core::catalog::today());
    let Some(dest) = app.dialog().file().set_file_name(name).add_filter("ZIP", &["zip"]).blocking_save_file() else { return Ok(None) };
    let dest = dest.into_path().map_err(|e| refused(&lib, "backup", Error::new(500, &e.to_string())))?;
    pinakes_core::exchange::backup_to(&lib, &dest).map_err(|e| refused(&lib, "backup", e))?;
    Ok(Some(dest.display().to_string()))
}

/// Puts back a copy chosen by the person, read from the disk a piece at a time. Null when cancelled.
#[tauri::command(async)]
fn restore(app: tauri::AppHandle, lib: Lib<'_>) -> Result<Option<Value>, Value> {
    let Some(from) = app.dialog().file().add_filter("ZIP", &["zip"]).blocking_pick_file() else { return Ok(None) };
    let from = from.into_path().map_err(|e| refused(&lib, "restore", Error::new(500, &e.to_string())))?;
    pinakes_core::exchange::restore_file(&lib, &from).map(Some).map_err(|e| refused(&lib, "restore", e))
}

fn refused(lib: &App, what: &str, e: Error) -> Value {
    if e.status >= 500 { lib.log(&format!("{what}: {} {}", e.msg, e.data)); }
    json!({ "error": e.msg, "data": e.data })
}

/// The folder for the copies the program makes by itself.
#[tauri::command(async)]
fn choose_folder(app: tauri::AppHandle) -> Option<String> {
    app.dialog().file().blocking_pick_folder()?.into_path().ok().map(|p| p.display().to_string())
}

/// Files of this computer, by where they are: large ones are never carried through the page. None when cancelled.
#[tauri::command(async)]
fn choose_files(app: tauri::AppHandle, kinds: Vec<String>) -> Vec<String> {
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    app.dialog().file().add_filter(kinds.join(", "), &kinds).blocking_pick_files().unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).map(|p| p.display().to_string()).collect()
}

/// Shows the folder of the data in the file manager.
#[tauri::command]
fn open_folder(app: tauri::AppHandle, lib: Lib<'_>) -> Result<(), String> {
    app.opener().open_path(lib.dir().display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// The pages written for others, in the browser.
#[tauri::command(async)]
fn open_site(app: tauri::AppHandle, lib: Lib<'_>) -> Result<(), String> {
    let p = pinakes_core::site::first(&lib).ok_or("Operazione non riuscita.")?;
    app.opener().open_path(p.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// The frame of the window, and what is seen before the page is drawn, light or dark as chosen; with no choice, as the system.
fn dress<R: tauri::Runtime>(w: &tauri::WebviewWindow<R>, tema: &str) {
    let _ = w.set_theme(match tema { "chiaro" => Some(Theme::Light), "scuro" => Some(Theme::Dark), _ => None });
    let dark = tema == "scuro" || tema != "chiaro" && w.theme().is_ok_and(|t| t == Theme::Dark);
    let _ = w.set_background_color(Some(if dark { Color(0x17, 0x14, 0x1a, 255) } else { Color(255, 255, 255, 255) }));
}
#[tauri::command]
fn set_theme<R: tauri::Runtime>(window: tauri::WebviewWindow<R>, tema: String) { dress(&window, &tema); }

/// The window as large as the screen, for who reads.
#[tauri::command]
fn full_screen<R: tauri::Runtime>(window: tauri::WebviewWindow<R>, on: bool) -> Result<(), String> { window.set_fullscreen(on).map_err(|e| e.to_string()) }

/// Opens a web page in the system browser, or a message ready to be sent in the mail program; nothing else is accepted.
#[tauri::command]
fn open_link<R: tauri::Runtime>(app: tauri::AppHandle<R>, url: String) -> Result<(), String> {
    if !["https://", "http://", "mailto:"].iter().any(|k| url.starts_with(k)) {
        return Err("url".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Opens a file of an archive with the program of this computer: a copy of it, so that the one kept here stays as it is.
#[tauri::command(async)]
fn open_file(app: tauri::AppHandle, lib: Lib<'_>, id: i64) -> Result<(), String> {
    // the kind was told by what the file holds: only pictures, PDF, sound and video are ever kept
    let (name, _, bytes) = pinakes_core::archives::read(&lib, id).map_err(|e| e.msg)?;
    show(&app, &format!("archivio-{id}"), &name, |f| f.write_all(&bytes))
}

/// The same for a file kept with an item. There it can be anything: what is not something to read, see or hear is only saved.
#[tauri::command(async)]
fn open_attachment(app: tauri::AppHandle, lib: Lib<'_>, id: i64) -> Result<(), String> {
    let (name, bytes) = pinakes_core::attachments::read(&lib, id).map_err(|e| e.msg)?;
    if !pinakes_core::attachments::opens(&name) { return Err("Operazione non riuscita.".into()); }
    show(&app, &format!("allegato-{id}"), &name, |f| f.write_all(&bytes))
}
/// The PDF of an issue (`p`) or of an article (`a`).
#[tauri::command(async)]
fn open_pdf(app: tauri::AppHandle, lib: Lib<'_>, what: String, id: i64) -> Result<(), String> {
    let (name, bytes) = pinakes_core::emeroteca::read(&lib, &what, id).map_err(|e| e.msg)?;
    show(&app, &format!("{}-{id}", if what == "a" { "articolo" } else { "fascicolo" }), &name, |f| f.write_all(&bytes))
}
/// A digital file, with the program this computer has for it: a copy of the ones kept here, the very file when it is only linked.
#[tauri::command(async)]
fn open_digital(app: tauri::AppHandle, lib: Lib<'_>, id: i64) -> Result<(), String> {
    let (name, path, linked) = pinakes_core::digital::file(&lib, id).map_err(|e| e.msg)?;
    if linked { return app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string()); }
    show(&app, &format!("digitale-{id}"), &name, |f| std::io::copy(&mut std::fs::File::open(&path)?, f).map(|_| ()))
}
fn show(app: &tauri::AppHandle, what: &str, name: &str, fill: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>) -> Result<(), String> {
    let to = lend(&lent(app).ok_or("Operazione non riuscita.")?, what, name, fill).map_err(|e| e.to_string())?;
    app.opener().open_path(to.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}
/// Where the copies given to other programs are: a folder of this program and of this person, never the one shared by all.
fn lent(app: &tauri::AppHandle) -> Option<std::path::PathBuf> { app.path().app_cache_dir().ok().map(|d| d.join("aperti")) }
/// Writes a copy in a new folder that only its owner opens; the one made before of the same thing goes. Nothing that is
/// already there is written over or followed.
fn lend(dir: &std::path::Path, what: &str, name: &str, fill: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>) -> std::io::Result<std::path::PathBuf> {
    let mut own = std::fs::DirBuilder::new();
    #[cfg(unix)] std::os::unix::fs::DirBuilderExt::mode(&mut own, 0o700);
    std::fs::create_dir_all(dir.parent().unwrap_or(dir))?;
    if let Err(e) = own.create(dir) { if !std::fs::symlink_metadata(dir)?.is_dir() { return Err(e); } }
    // still open in another program, on some systems it cannot go: it goes the next time
    for f in std::fs::read_dir(dir)?.flatten().filter(|f| f.file_name().to_string_lossy().rsplit_once('-').is_some_and(|x| x.0 == what)) { let _ = std::fs::remove_dir_all(f.path()); }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
    let to = dir.join(format!("{what}-{now}"));
    own.create(&to)?;
    let to = to.join(name);
    fill(&mut std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?)?;
    Ok(to)
}

/// What the page asks through `cover:`.
fn picture(lib: &App, uri: &http::Uri) -> http::Response<Vec<u8>> {
    let path = format!("/api/covers{}", uri.path_and_query().map(|p| p.as_str()).unwrap_or(""));
    match lib.handle(Req::new("GET", &path, vec![])) {
        Reply::File { mime, bytes, .. } => http::Response::builder().header("Content-Type", mime)
            // the page reads the colours of a cover: the scheme answers to this window alone
            .header("Access-Control-Allow-Origin", "*")
            // the address of a cover changes with its picture
            .header("Cache-Control", if path.contains("?v=") { "max-age=31536000, immutable" } else { "no-store" }).body(bytes),
        _ => http::Response::builder().status(404).body(vec![]),
    }.unwrap()
}

/// What the page asks through `libro:`: the digital files and what is inside them, and nothing else. A player asks for a part
/// at a time; the answer is held in memory, so a part is never large.
fn digital(lib: &App, uri: &http::Uri, range: &str) -> http::Response<Vec<u8>> {
    const PART: u64 = 4 << 20;
    let path = format!("/api{}", uri.path_and_query().map(|p| p.as_str()).unwrap_or(""));
    let no = |s: u16| http::Response::builder().status(s).body(vec![]).unwrap();
    if !path.starts_with("/api/digital/") { return no(404); }
    let head = |mime: &str| http::Response::builder().header("Content-Type", mime).header("Access-Control-Allow-Origin", "*").header("X-Content-Type-Options", "nosniff");
    match lib.handle(Req::new("GET", &path, vec![])) {
        Reply::File { mime, bytes, .. } => head(&mime).body(bytes).unwrap(),
        Reply::Disk { mime, path, .. } => {
            let large = std::fs::metadata(&path).is_ok_and(|m| m.len() > 16 * PART);
            let Ok(s) = pinakes_core::digital::sent(&path, if range.is_empty() && large { "bytes=0-" } else { range }, PART) else { return no(404) };
            let mut out = vec![];
            if s.len > 0 && pinakes_core::digital::pour(&path, &s, &mut out).is_err() { return no(404); }
            let mut r = head(&mime).status(s.status);
            for l in s.head.lines() { if let Some((k, v)) = l.split_once(": ") { r = r.header(k, v); } }
            r.body(out).unwrap()
        }
        Reply::Json(s, _) => no(s),
    }
}
/// A command written in a terminal is answered there, without a window.
fn terminal(args: &[String]) -> i32 {
    // on Windows a program with a window has no terminal of its own: it takes the one it was called from
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn AttachConsole(process: u32) -> i32; }
        unsafe { AttachConsole(u32::MAX); }
    }
    use pinakes_core::cli;
    use std::io::{IsTerminal, Write};
    let first = args.first().map(String::as_str).unwrap_or("");
    if first == "--version" { println!("{}", env!("CARGO_PKG_VERSION")); return 0; }
    if first != "search" && first != "add" && first != "export" { print!("{}", cli::HELP); return 0; }
    let Some(dir) = cli::folder(ID).filter(|d| d.join("biblioteca.db").is_file()) else { eprintln!("There is no library yet: open Pinakes Desktop once, or set PINAKES_DATA_DIR."); return 1 };
    let mut lang = String::new();
    let done = App::open(&dir).and_then(|app| {
        if let Reply::Json(_, s) = app.handle(Req::new("GET", "/api/settings", vec![])) { lang = s["lingua"].as_str().unwrap_or("").into(); }
        cli::run(&app, args)
    });
    match done {
        // who reads may have gone away: head, for example
        Ok(b) => {
            // a file or another program takes the data as they are; a terminal obeys what is written on it
            let mut out = std::io::stdout();
            let b = if out.is_terminal() { cli::plain(&String::from_utf8_lossy(&b)).into_bytes() } else { b };
            let _ = out.write_all(&b);
            0
        }
        Err(e) => { eprintln!("{}", cli::plain(&say(&lang, &e.msg))); 1 }
    }
}
/// As in tauri.conf.json: the folder of the data has this name.
const ID: &str = "it.fabiodalez.pinakes.desktop";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if pinakes_core::cli::meant(&args) { std::process::exit(terminal(&args)); }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // where the window was and how large; whether it was hidden is left out, or a failed start would hide the next one
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build())
        .register_asynchronous_uri_scheme_protocol("cover", |ctx, req, responder| {
            let lib = ctx.app_handle().state::<Arc<App>>().inner().clone();
            std::thread::spawn(move || responder.respond(picture(&lib, req.uri())));
        })
        .register_asynchronous_uri_scheme_protocol("libro", |ctx, req, responder| {
            let lib = ctx.app_handle().state::<Arc<App>>().inner().clone();
            std::thread::spawn(move || responder.respond(digital(&lib, req.uri(), req.headers().get("range").and_then(|r| r.to_str().ok()).unwrap_or(""))));
        })
        .setup(|app| {
            let dir: std::path::PathBuf = match std::env::var_os("PINAKES_DATA_DIR") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            let handle = app.handle().clone();
            // what was given to other programs the last time
            if let Some(d) = lent(&handle) { let _ = std::fs::remove_dir_all(d); }
            match App::open(&dir) {
                Ok(lib) => ready(&handle, lib),
                Err(e) => cannot_open(handle, dir, e),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api, upload, save, save_picture, backup, restore, choose_folder, open_folder, open_site, open_link, open_file, open_attachment, open_pdf, open_digital, choose_files, full_screen, set_theme, updates::check_update, updates::install_update])
        .run(tauri::generate_context!())
        .expect("Pinakes Desktop could not start");
}

/// The window can ask for the library from now on. Whole copies go to their folder while the program is open.
fn ready(app: &tauri::AppHandle, lib: App) {
    let lib = Arc::new(lib);
    app.manage(lib.clone());
    if let (Some(w), Reply::Json(_, s)) = (app.get_webview_window("main"), lib.handle(Req::new("GET", "/api/settings", vec![]))) { dress(&w, s["tema"].as_str().unwrap_or("")); }
    let pages = app.clone();
    pinakes_core::home::attach(&lib, Box::new(move |p| pages.asset_resolver().get(p.into()).map(|a| a.bytes)));
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        lib.handle(Req::new("POST", "/api/copies/external", vec![]));
        // the folders one follows are read a little at a time, so that the window never waits for them
        while matches!(lib.handle(Req::new("POST", "/api/folders/scan", vec![])), Reply::Json(200, v) if v["finito"] == false && v["letti"] != 0) {}
        // the news of the chosen days; without a network they are tried again an hour later
        for _ in 0..6 { lib.handle(Req::new("POST", "/api/news/due", vec![])); std::thread::sleep(std::time::Duration::from_secs(3600)); }
    });
}

/// The words of the interface, for the messages shown before it.
fn say(lang: &str, s: &str) -> String {
    serde_json::from_str::<Value>(pinakes_core::words::sheet(lang)).ok().and_then(|v| v[s].as_str().map(String::from)).unwrap_or(s.into())
}

/// Without its library the window has nothing to show. A damaged one can be put back from its last copy;
/// anything else is said, and the program leaves.
fn cannot_open(app: tauri::AppHandle, dir: std::path::PathBuf, e: Error) {
    let window = app.get_webview_window("main");
    if let Some(w) = &window { let _ = w.hide(); }
    pinakes_core::log(&dir, &format!("the library does not open: {} {}", e.msg, e.data));
    let last = copies::latest(&dir).filter(|_| e.data["danneggiata"] == true);
    let lang = last.as_ref().map(|l| l.1.clone()).unwrap_or_default();
    let t = move |s: &str| say(&lang, s);
    let text = format!("{}\n\n{}", t(&e.msg), dir.display());
    let Some((when, _)) = last else {
        app.dialog().message(text).title("Pinakes Desktop").kind(MessageDialogKind::Error).show(|_| std::process::exit(1));
        return;
    };
    let text = format!("{text}\n\n{}", t("È possibile ripristinare l'ultima copia, del {d}. Il file danneggiato resta nella cartella.").replace("{d}", &when));
    let buttons = MessageDialogButtons::OkCancelCustom(t("Ripristina"), t("Esci"));
    let asked = app.clone();
    let answer = move |yes: bool| {
        if !yes { std::process::exit(1) }
        match copies::rescue(&dir).and_then(|_| App::open(&dir)) {
            Ok(lib) => {
                ready(&app, lib);
                if let Some(w) = window {
                    let _ = w.eval("location.reload()");
                    let _ = w.show();
                }
            }
            Err(e) => app.dialog().message(t(&e.msg)).title("Pinakes Desktop").kind(MessageDialogKind::Error).show(|_| std::process::exit(1)),
        }
    };
    // nobody can press the button in a trial of a development build
    if cfg!(debug_assertions) && std::env::var_os("PINAKES_ANSWER").is_some() {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            answer(true)
        });
        return;
    }
    asked.dialog().message(text).title("Pinakes Desktop").kind(MessageDialogKind::Warning).buttons(buttons).show(answer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};

    /// The real commands on a window that nobody sees.
    fn window() -> (tauri::App<MockRuntime>, tauri::WebviewWindow<MockRuntime>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_builder().invoke_handler(tauri::generate_handler![api, upload, open_link, set_theme]).build(mock_context(noop_assets())).unwrap();
        app.manage(Arc::new(App::open(dir.path()).unwrap()));
        let w = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        (app, w, dir)
    }
    fn ask(w: &tauri::WebviewWindow<MockRuntime>, cmd: &str, body: InvokeBody, path: Option<&str>) -> Result<Value, Value> {
        let mut headers = http::HeaderMap::new();
        if let Some(p) = path { headers.insert("x-path", p.parse().unwrap()); }
        let url = if cfg!(any(windows, target_os = "android")) { "http://tauri.localhost" } else { "tauri://localhost" };
        get_ipc_response(w, tauri::webview::InvokeRequest { cmd: cmd.into(), callback: tauri::ipc::CallbackFn(0), error: tauri::ipc::CallbackFn(1), url: url.parse().unwrap(), body, headers, invoke_key: INVOKE_KEY.into() })
            .map(|b| b.deserialize::<Value>().unwrap())
    }
    fn call(w: &tauri::WebviewWindow<MockRuntime>, method: &str, path: &str, body: Value) -> Value {
        ask(w, "api", InvokeBody::Json(json!({ "method": method, "path": path, "body": body })), None).unwrap()
    }

    #[test]
    fn the_window_talks_to_the_library() {
        let (_app, w, _dir) = window();
        let b = call(&w, "POST", "/api/books", json!({ "titolo": "Dalla finestra" }));
        assert!(b["status"] == 201 || b["status"] == 200, "{b}");
        assert_eq!(call(&w, "GET", "/api/books", Value::Null)["body"]["items"][0]["titolo"], "Dalla finestra");
        assert_eq!(call(&w, "GET", "/api/books/999", Value::Null)["status"], 404);
        // a file does not go through this door
        assert_eq!(call(&w, "GET", "/api/export", Value::Null)["status"], 400);
    }

    #[test]
    fn a_picture_goes_in_and_comes_out() {
        let (app, w, _dir) = window();
        let id = call(&w, "POST", "/api/books", json!({ "titolo": "Con copertina" }))["body"]["id"].clone();
        let png = include_bytes!("../icons/32x32.png").to_vec();
        let r = ask(&w, "upload", InvokeBody::Raw(png.clone()), Some(&format!("/api/books/{id}/cover"))).unwrap();
        assert_eq!(r["status"], 200, "{r}");
        assert!(ask(&w, "upload", InvokeBody::Raw(png), None).is_err(), "without saying where");
        let lib = app.state::<Arc<App>>();
        let got = picture(&lib, &format!("cover://localhost/{id}?v=1").parse().unwrap());
        assert!(got.status() == 200 && got.headers()["cache-control"].to_str().unwrap().contains("immutable") && !got.body().is_empty());
        assert_eq!(picture(&lib, &"cover://localhost/999".parse().unwrap()).status(), 404);
    }

    #[test]
    fn a_copy_for_another_program_is_new_and_private() {
        let dir = tempfile::tempdir().unwrap();
        let (lent, own) = (dir.path().join("cache/aperti"), dir.path().join("mio.txt"));
        std::fs::write(&own, "mio").unwrap();
        let put = |b: &'static [u8]| lend(&lent, "digitale-1", "a.epub", move |f| f.write_all(b)).unwrap();
        let (a, b) = (put(b"uno"), put(b"due"));
        assert!(!a.exists() && std::fs::read(&b).unwrap() == b"due", "one copy for each file, always a new one");
        let other = lend(&lent, "digitale-12", "a.epub", |f| f.write_all(b"tre")).unwrap();
        put(b"uno");
        assert!(other.exists(), "the copy of another file stays");
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            for d in [lent.as_path(), other.parent().unwrap()] { assert_eq!(d.metadata().unwrap().permissions().mode() & 0o777, 0o700); }
            // somebody else put a link where the folder goes: nothing is written through it
            let trap = dir.path().join("trappola");
            std::os::unix::fs::symlink(dir.path(), &trap).unwrap();
            assert!(lend(&trap, "digitale-1", "mio.txt", |f| f.write_all(b"altro")).is_err());
        }
        assert_eq!(std::fs::read(&own).unwrap(), b"mio");
    }

    #[test]
    fn a_recording_comes_a_part_at_a_time() {
        let (app, w, dir) = window();
        let id = call(&w, "POST", "/api/books", json!({ "titolo": "Da ascoltare" }))["body"]["id"].clone();
        let from = dir.path().join("voce.mp3");
        let bytes: Vec<u8> = b"ID3".iter().copied().chain((0..5 << 20).map(|n| n as u8)).collect();
        std::fs::write(&from, &bytes).unwrap();
        let f = call(&w, "POST", "/api/digital", json!({ "libro_id": id, "percorso": from }));
        assert_eq!(f["status"], 201, "{f}");
        let (lib, at) = (app.state::<Arc<App>>(), format!("libro://localhost/digital/{}/file", f["body"]["id"]).parse().unwrap());
        let r = digital(&lib, &at, "bytes=2-5");
        assert_eq!((r.status().as_u16(), &r.body()[..], r.headers()["content-range"].to_str().unwrap()), (206, &bytes[2..6], &*format!("bytes 2-5/{}", bytes.len())));
        // it asks for all the rest, and is given a part of it
        let r = digital(&lib, &at, "bytes=3-");
        assert!(r.status() == 206 && r.body().len() == 4 << 20 && r.body()[..] == bytes[3..3 + (4 << 20)]);
        assert_eq!(digital(&lib, &at, "bytes=999999999-").status(), 416);
        assert_eq!(digital(&lib, &"libro://localhost/settings".parse().unwrap(), "").status(), 404, "nothing but the digital files");
    }

    #[test]
    fn the_name_of_a_picture_keeps_its_accents() {
        assert_eq!(percent_decode("Generi%20negli%20anni%2C%20%C3%A8.png"), "Generi negli anni, è.png");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%E0"), "%zz\u{fffd}");
    }

    #[test]
    fn the_window_takes_the_theme() {
        let (_app, w, _dir) = window();
        for tema in ["scuro", "chiaro", "", "?"] { assert!(ask(&w, "set_theme", InvokeBody::Json(json!({ "tema": tema })), None).is_ok(), "{tema}"); }
    }

    #[test]
    fn only_web_pages_are_opened() {
        let (_app, w, _dir) = window();
        for u in ["file:///etc/passwd", "javascript:alert(1)", "ssh://x", ""] {
            assert_eq!(ask(&w, "open_link", InvokeBody::Json(json!({ "url": u })), None), Err(json!("url")), "{u}");
        }
    }

    #[test]
    fn the_first_words_are_in_every_language() {
        for l in &pinakes_core::words::LANGS[1..] { assert_ne!(say(l, "Ripristina"), "Ripristina", "{l}"); }
        assert_eq!(say("it", "Ripristina"), "Ripristina");
    }
}
