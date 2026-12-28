//! The icon beside the clock of the system (the menu bar of macOS, the notification area of Windows, the panel of
//! Linux), its menu, the small window it opens, and the program that stays behind it when its window is closed.
//!
//! Nothing here is on unless the person turns it on (`lock::ICON`, `lock::STAYS`: of this computer). The menu is made
//! from what the library says through the door of the window (`App::handle`), so behind a shut lock there is nothing
//! to make it from but «Apri Pinakes» and «Esci da Pinakes». It is written again when what it says has changed: after every change made
//! from a window, and every half a minute for the minutes of the timer and the notices that come with the days.
//!
//! The program never stays where nobody can bring it back: `stays` says when closing the window may put it away.
use pinakes_core::{db, lock, App, Reply, Req};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{menu::{Menu, MenuItem, PredefinedMenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle, Manager, Runtime};

/// The name of the icon among those of the program, and the label of the small window.
const ICON: &str = "pinakes";
pub const QUICK: &str = "rapida";
/// What the entry of the login puts after the name of the program: it starts behind its icon.
pub const HIDDEN: &str = "--nascosto";
/// The sign of the logo alone, black on nothing, 66 points a side: macOS colours it as the bar wants (tools/tray-icon.py).
const SIGN: &[u8] = include_bytes!("../icons/tray.rgba");

/// What the menu is made from.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Seen {
    pub lang: String,
    /// The window is shut by its lock: nothing below is read.
    pub shut: bool,
    /// There is a lock to shut it with.
    pub lock: bool,
    /// The minutes of the timer, going or standing still.
    pub clock: Option<i64>,
    /// With no timer, the item one is reading: the one begun last, when they are several.
    pub reading: Option<(i64, String)>,
    /// The notices not yet seen.
    pub notices: i64,
}

/// Reads it from the library, through the door of the window.
pub fn seen(lib: &App) -> Seen {
    let get = |p: &str| match lib.handle(Req::new("GET", p, vec![])) { Reply::Json(200, v) => v, _ => Value::Null };
    let l = get("/api/lock");
    let mut s = Seen { lang: l["lingua"].as_str().unwrap_or("").into(), shut: l["chiuso"] == true, lock: l["impostato"] == true || l["chiuso"] == true, ..Default::default() };
    if s.shut { return s; }
    s.clock = get("/api/timer")["cronometro"]["secondi"].as_i64().map(|x| x / 60);
    if s.clock.is_none() {
        // as the overview lists them: the last one added first. Among those, the one begun last
        let all = get("/api/books?stato=in_lettura&desiderata=0&per=50");
        let mut best: Option<&Value> = None;
        for b in all["items"].as_array().into_iter().flatten() {
            if best.is_none_or(|x| b["date_started"].as_str().unwrap_or("") > x["date_started"].as_str().unwrap_or("")) { best = Some(b); }
        }
        s.reading = best.and_then(|b| Some((b["id"].as_i64()?, b["titolo"].as_str()?.to_string())));
    }
    s.notices = get("/api/notices")["da_vedere"].as_i64().unwrap_or(0);
    s
}

/// A line of the menu: something to do, with the name it is asked by, or a rule between two groups.
#[derive(Debug, Clone, PartialEq)]
pub enum Line { Do(String, String), Rule }

/// A title in a menu: not longer than a menu is wide, and with no sign the system would take for a shortcut.
fn title(s: &str) -> String {
    let short: String = s.chars().take(47).collect();
    (if short.len() < s.len() { format!("{}…", short.trim_end()) } else { short }).replace('&', "&&")
}

/// The menu, in the language of the library.
pub fn lines(s: &Seen) -> Vec<Line> {
    let t = |x: &str| super::say(&s.lang, x);
    let line = |id: &str, text: String| Line::Do(id.into(), text);
    let mut v = vec![line("apri", t("Apri Pinakes")), line("rapida", t("Aggiungi o cerca…"))];
    if !s.shut {
        let mut more = vec![];
        if let Some(m) = s.clock { more.push(line("ferma", t("Ferma il cronometro ({n} min)").replace("{n}", &m.to_string()))); }
        else if let Some((id, name)) = &s.reading { more.push(line(&format!("avvia:{id}"), t("Avvia il cronometro: {t}").replace("{t}", &title(name)))); }
        if s.notices > 0 { more.push(line("avvisi", t("Avvisi ({n})").replace("{n}", &s.notices.to_string()))); }
        if s.lock { more.push(line("blocca", t("Blocca"))); }
        if !more.is_empty() { v.push(Line::Rule); v.extend(more); }
    }
    v.push(Line::Rule);
    v.push(line("esci", t("Esci da Pinakes")));
    v
}

/// What is kept of the icon while the program runs.
pub struct Tray {
    wake: Mutex<mpsc::Sender<()>>,
    /// The menu as it was last written, not to write it again for nothing.
    shown: Mutex<Vec<Line>>,
    /// Why there is no icon, when it was asked for: `libreria` (Linux without its library), or what the system answered.
    why: Mutex<String>,
    /// One at a time: the settings and the half minute may ask together, and two icons must not come of it.
    busy: Mutex<()>,
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }
fn library<R: Runtime>(app: &AppHandle<R>) -> Option<Arc<App>> { app.try_state::<Arc<App>>().map(|l| l.inner().clone()) }
fn chosen(lib: &App, k: &str) -> bool { db::setting(&lib.db(), k).ok().flatten().as_deref() == Some("1") }
fn there<R: Runtime>(app: &AppHandle<R>) -> bool { app.tray_by_id(ICON).is_some() }

/// On Linux the icon is drawn by a library of the system (libayatana-appindicator3, or the older libappindicator3)
/// that is looked for when the first icon is made, and without it the program stops there. So it is looked for first,
/// where the system would: the folders of `LD_LIBRARY_PATH` (an AppImage brings it along) and the list of `ldconfig`.
pub fn indicator_there(folders: &[std::path::PathBuf], listed: &str) -> bool {
    const NAMES: [&str; 2] = ["libayatana-appindicator3.so.1", "libappindicator3.so.1"];
    NAMES.iter().any(|n| listed.contains(n) || folders.iter().any(|d| d.join(n).exists()))
}
fn can_draw() -> bool {
    if !cfg!(target_os = "linux") { return true; }
    let folders: Vec<std::path::PathBuf> = std::env::var_os("LD_LIBRARY_PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let listed = std::process::Command::new("ldconfig").arg("-p").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    indicator_there(&folders, &listed)
}

/// What the desktop answers when asked whether somebody shows the icons of the programs: `(true,)` or `(<true>,)`.
pub fn host_said(answer: &str) -> bool { answer.contains("true") }
/// Whether the icon, once made, is where the person can find it.
///
/// macOS: yes. The icon of the Dock stays too, and a click on it brings the window back (`RunEvent::Reopen`).
/// Windows: yes. It is in the notification area or one click away, under its arrow.
/// Linux: only if the desktop says that somebody is showing such icons (GNOME without an extension shows none, and
/// nothing fails). It is asked with `gdbus`, which comes with GLib; with no answer the icon is taken as not in sight.
fn in_sight() -> bool {
    if !cfg!(target_os = "linux") { return true; }
    let asked = std::process::Command::new("gdbus").args(["call", "--session", "--timeout", "2", "--dest", "org.kde.StatusNotifierWatcher", "--object-path", "/StatusNotifierWatcher", "--method", "org.freedesktop.DBus.Properties.Get", "org.kde.StatusNotifierWatcher", "IsStatusNotifierHostRegistered"]).output();
    asked.is_ok_and(|o| o.status.success() && host_said(&String::from_utf8_lossy(&o.stdout)))
}

/// Whether closing the window puts it away behind the icon instead of ending the program: the person asked for it,
/// the icon is there, and it is in sight. In every other case the window closes and the program ends, as it always did.
pub fn stays<R: Runtime>(app: &AppHandle<R>) -> bool {
    library(app).is_some_and(|lib| chosen(&lib, lock::STAYS)) && there(app) && in_sight()
}
/// Whether a start at login may leave the window out of sight: the same question, whatever was chosen for the closing.
pub fn starts_hidden<R: Runtime>(app: &AppHandle<R>, args: &[String]) -> bool {
    // on Windows the entry is written without quotes: a folder with a space in its name breaks the path in pieces,
    // and the word is not the first one any more
    args.iter().any(|a| a == HIDDEN) && there(app) && in_sight()
}

/// The window comes forward, on a page when one is given. Also from behind the icon, where it is not even on the screen.
pub fn front<R: Runtime>(app: &AppHandle<R>, page: &str) { crate::notify::front(app, page); }

/// Tells the windows something that happened outside their page, by the name the pages listen for: all of them, or the large one alone.
fn tell<R: Runtime>(app: &AppHandle<R>, what: &str, main_only: bool) {
    for (label, w) in app.webview_windows() {
        if main_only && label != "main" { continue; }
        let _ = w.eval(format!("window.dispatchEvent(new Event({}))", json!(what)));
    }
}
/// The lock has just been shut from outside a page: each window draws its screen now, not at its next question.
pub fn shut_all<R: Runtime>(app: &AppHandle<R>) { tell(app, "pinakes-blocco", false); }
/// And it has just been opened in one window: the others take their screen away now, not at their next look.
pub fn open_all<R: Runtime>(app: &AppHandle<R>) { tell(app, "pinakes-sblocco", false); }

/// The window goes behind the icon. With «Blocca quando la finestra viene nascosta», it is shut as well.
pub fn put_away<R: Runtime>(w: &tauri::Window<R>) {
    let _ = w.hide();
    let app = w.app_handle();
    if let Some(lib) = library(app) {
        if chosen(&lib, lock::HIDDEN) && lock::close(&lib).unwrap_or(false) { shut_all(app); }
    }
    refresh(app);
}

/// The small window, always above the others: one field to look for an item or to add it (ui/js/quick.js).
pub fn quick<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(QUICK) { let _ = (w.unminimize(), w.show(), w.set_focus()); return; }
    let made = tauri::WebviewWindowBuilder::new(app, QUICK, tauri::WebviewUrl::App("index.html#/rapida".into()))
        .title("Pinakes").inner_size(420.0, 520.0).min_inner_size(340.0, 400.0).always_on_top(true).maximizable(false).minimizable(false).disable_drag_drop_handler().build();
    if let (Err(e), Some(lib)) = (made, library(app)) { lib.log(&format!("the quick window did not open: {e}")); }
}

/// A line of the menu was chosen. Everything goes through the door of the window: shut, it does nothing.
pub fn pressed<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let Some(lib) = library(app) else { return };
    let timer = |b: Value| matches!(lib.handle(Req::new("POST", "/api/timer", b.to_string().into_bytes())), Reply::Json(200, _));
    match id.split_once(':').unwrap_or((id, "")) {
        ("apri", _) => front(app, ""),
        ("rapida", _) => quick(app),
        ("avvia", book) => { if timer(json!({ "azione": "avvia", "libro_id": book.parse::<i64>().unwrap_or(0) })) { tell(app, "pinakes-cronometro", false); } }
        // the count stops now; where one got to is asked by the window, as «Ferma e segna» does
        ("ferma", _) => { timer(json!({ "azione": "pausa" })); front(app, ""); tell(app, "pinakes-ferma", true); }
        ("avvisi", _) => front(app, "/avvisi"),
        ("blocca", _) => { if lock::close(&lib).unwrap_or(false) { shut_all(app); } }
        ("esci", _) => app.exit(0),
        _ => {}
    }
    refresh(app);
}

fn menu<R: Runtime>(app: &AppHandle<R>, lines: &[Line]) -> tauri::Result<Menu<R>> {
    let m = Menu::new(app)?;
    for l in lines {
        match l {
            Line::Rule => m.append(&PredefinedMenuItem::separator(app)?)?,
            Line::Do(id, text) => m.append(&MenuItem::with_id(app, id.as_str(), text, true, None::<&str>)?)?,
        }
    }
    Ok(m)
}

fn make<R: Runtime>(app: &AppHandle<R>, lines: &[Line]) -> tauri::Result<()> {
    let mac = cfg!(target_os = "macos");
    // macOS: the sign alone, which the bar colours by itself. Elsewhere the icon of the program, in its colours
    let icon = if mac { tauri::image::Image::new(SIGN, 66, 66) } else { app.default_window_icon().cloned().unwrap_or(tauri::image::Image::new(SIGN, 66, 66)) };
    TrayIconBuilder::with_id(ICON).icon(icon).icon_as_template(mac).tooltip("Pinakes Desktop").menu(&menu(app, lines)?)
        // macOS: a click opens the menu, as in every other icon of its bar. Windows: the left button opens the window, the right one the menu
        .show_menu_on_left_click(mac)
        .on_menu_event(|app, e| pressed(app, e.id().as_ref()))
        .on_tray_icon_event(|tray, e| {
            if let (false, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) = (cfg!(target_os = "macos"), e) { front(tray.app_handle(), ""); }
        })
        .build(app)?;
    Ok(())
}

/// Makes the icon be as the settings say, and its menu say what there is now. From any thread.
pub fn apply<R: Runtime>(app: &AppHandle<R>) {
    let (Some(lib), Some(t)) = (library(app), app.try_state::<Tray>()) else { return };
    let _one = held(&t.busy);
    if !chosen(&lib, lock::ICON) {
        if let Some(i) = app.remove_tray_by_id(ICON) { let _ = i.set_visible(false); }
        held(&t.shown).clear();
        held(&t.why).clear();
        // it was offered because of the icon: a program that opens at login in full view was not asked for
        if login(app) == Some(true) { let _ = set_login(app, false); }
        return;
    }
    let now = lines(&seen(&lib));
    if let Some(i) = app.tray_by_id(ICON) {
        let mut shown = held(&t.shown);
        if *shown != now && menu(app, &now).and_then(|m| i.set_menu(Some(m))).is_ok() { *shown = now; }
        return;
    }
    // tried once: what stopped it the first time would stop it every half a minute
    if !held(&t.why).is_empty() { return; }
    let made = if can_draw() { make(app, &now).map_err(|e| e.to_string()) } else { Err("libreria".into()) };
    match made {
        // said once at each start: it is what tells, afterwards, whether the program could have stayed behind it
        Ok(()) => { *held(&t.shown) = now; lib.log(&format!("the icon beside the clock is there{}", if in_sight() { "" } else { ", but nobody shows it" })); }
        Err(e) => { lib.log(&format!("no icon beside the clock: {e}")); *held(&t.why) = e; }
    }
}

/// Something changed that the menu may say: it is written again in a moment, away from who is waiting for an answer.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    if let Some(t) = app.try_state::<Tray>() { let _ = held(&t.wake).send(()); }
}

/// When the program starts: the icon, if it was asked for, and who keeps its menu up to date.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let (wake, woken) = mpsc::channel();
    app.manage(Tray { wake: Mutex::new(wake), shown: Default::default(), why: Default::default(), busy: Default::default() });
    apply(app);
    let app = app.clone();
    std::thread::spawn(move || loop {
        if woken.recv_timeout(std::time::Duration::from_secs(30)) == Err(mpsc::RecvTimeoutError::Disconnected) { break; }
        // many changes in a row are one
        std::thread::sleep(std::time::Duration::from_millis(300));
        while woken.try_recv().is_ok() {}
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply(&app)));
    });
}

/// The name of the entry of the login. On macOS it is the name of a file among the LaunchAgents, which are called as
/// the programs are; on Windows and Linux it is what the person reads in the list of what starts with the system.
pub fn login_name() -> &'static str { if cfg!(target_os = "macos") { super::ID } else { "Pinakes Desktop" } }
/// Whether the program is among those that open at login, as the system has it: None when it cannot be known.
fn login<R: Runtime>(app: &AppHandle<R>) -> Option<bool> {
    app.try_state::<tauri_plugin_autostart::AutoLaunchManager>()?.is_enabled().ok()
}
fn set_login<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<(), String> {
    let l = app.try_state::<tauri_plugin_autostart::AutoLaunchManager>().ok_or("Operazione non riuscita.")?;
    (if on { l.enable() } else { l.disable() }).map_err(|e| e.to_string())
}

/// For the settings: the system, whether the icon is there (and `why` not), whether it is in sight, whether the
/// program opens at login.
fn state<R: Runtime>(app: &AppHandle<R>) -> Value {
    let why = app.try_state::<Tray>().map(|t| held(&t.why).clone()).unwrap_or_default();
    json!({ "system": std::env::consts::OS, "icon": there(app), "sight": there(app) && in_sight(), "login": login(app), "why": why })
}

/// The settings of the icon were changed, or are being shown: the icon follows them at once, and says how it is.
#[tauri::command(async)]
pub fn desk<R: Runtime>(app: AppHandle<R>) -> Value {
    // a new try, for who has just installed what was missing
    if let Some(t) = app.try_state::<Tray>() { held(&t.why).clear(); }
    apply(&app);
    state(&app)
}

/// «Apri all'accesso»: the program among those the system opens at login, behind its icon. Without the icon it is refused.
#[tauri::command(async)]
pub fn desk_login<R: Runtime>(app: AppHandle<R>, on: bool) -> Result<Value, Value> {
    let no = |e: String| { if let Some(lib) = library(&app) { lib.log(&format!("the entry of the login was not written: {e}")); } json!({ "error": "Operazione non riuscita.", "data": { "detail": e } }) };
    if on && !there(&app) { return Err(no("no icon".into())); }
    set_login(&app, on).map_err(no)?;
    Ok(state(&app))
}

/// The small window closes with Esc. The page cannot close its own window, and this closes no other.
#[tauri::command]
pub fn quick_close<R: Runtime>(window: tauri::WebviewWindow<R>) { if window.label() == QUICK { let _ = window.close(); } }

/// From the small window: the large one comes forward on a page of the library.
#[tauri::command]
pub fn show_main<R: Runtime>(app: AppHandle<R>, page: String) {
    // only an address of the pages, written as they write theirs
    if page.starts_with('/') && !page.contains(['\n', '\r']) { front(&app, &page); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};

    fn call(lib: &App, method: &str, path: &str, body: Value) -> Value {
        match lib.handle(Req::new(method, path, body.to_string().into_bytes())) { Reply::Json(s, v) => { assert!(s < 300, "{method} {path}: {s} {v}"); v } _ => panic!("{path}") }
    }
    fn library_in(lang: &str) -> (Arc<App>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let lib = App::open(dir.path()).unwrap();
        call(&lib, "PUT", "/api/settings", json!({ "lingua": lang }));
        (Arc::new(lib), dir)
    }
    fn reading(lib: &App, title: &str, since: &str) -> i64 {
        call(lib, "POST", "/api/books", json!({ "titolo": title, "stato_lettura": "in_lettura", "date_started": since }))["id"].as_i64().unwrap()
    }
    fn names(l: &[Line]) -> Vec<&str> { l.iter().map(|x| match x { Line::Do(id, _) => id.as_str(), Line::Rule => "-" }).collect() }
    fn texts(l: &[Line]) -> Vec<&str> { l.iter().filter_map(|x| match x { Line::Do(_, t) => Some(t.as_str()), Line::Rule => None }).collect() }
    /// A program with its library and a window nobody sees; no icon is ever made here.
    fn program(lib: &Arc<App>) -> (tauri::App<MockRuntime>, tauri::WebviewWindow<MockRuntime>) {
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        app.manage(lib.clone());
        let w = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        (app, w)
    }

    #[test]
    fn an_empty_library_has_the_shortest_menu() {
        let (lib, _dir) = library_in("it");
        let s = seen(&lib);
        assert_eq!(s, Seen { lang: "it".into(), ..Default::default() });
        assert_eq!(lines(&s), [Line::Do("apri".into(), "Apri Pinakes".into()), Line::Do("rapida".into(), "Aggiungi o cerca…".into()), Line::Rule, Line::Do("esci".into(), "Esci da Pinakes".into())]);
    }

    #[test]
    fn the_menu_says_what_one_is_reading_the_timer_the_notices_and_the_lock() {
        let (lib, _dir) = library_in("it");
        let old = reading(&lib, "Il nome della rosa", "2026-01-10");
        let new = reading(&lib, "Lessico famigliare & altro", "2026-03-02");
        call(&lib, "POST", "/api/books", json!({ "titolo": "Non iniziato" }));
        // the one begun last, not the one added last: this was added later and begun earlier
        reading(&lib, "Aggiunto dopo", "2025-12-01");
        let s = seen(&lib);
        assert_eq!((s.reading.clone(), s.clock, s.notices, s.lock), (Some((new, "Lessico famigliare & altro".into())), None, 0, false));
        let l = lines(&s);
        assert_eq!(names(&l), ["apri", "rapida", "-", &format!("avvia:{new}"), "-", "esci"]);
        assert_eq!(texts(&l)[2], "Avvia il cronometro: Lessico famigliare && altro", "a sign of a shortcut is written twice, to be read once");
        // the timer is going: it is the only thing to do with it, whatever one is reading
        call(&lib, "POST", "/api/timer", json!({ "azione": "avvia", "libro_id": old }));
        let s = seen(&lib);
        assert_eq!((s.clock, s.reading.clone()), (Some(0), None));
        assert_eq!(texts(&lines(&s))[2], "Ferma il cronometro (0 min)");
        assert_eq!(texts(&lines(&Seen { clock: Some(23), ..s.clone() }))[2], "Ferma il cronometro (23 min)");
        // a late loan is a notice not yet seen
        let b = call(&lib, "POST", "/api/books", json!({ "titolo": "Prestato" }))["id"].as_i64().unwrap();
        call(&lib, "POST", "/api/loans", json!({ "libro_id": b, "persona": "Marta", "data_prestito": "2020-01-01", "data_scadenza": "2020-01-10" }));
        call(&lib, "PUT", "/api/lock", json!({ "password": "una parola lunga" }));
        let s = seen(&lib);
        assert!(s.notices == 1 && s.lock && !s.shut, "{s:?}");
        let l = lines(&s);
        assert_eq!(names(&l), ["apri", "rapida", "-", "ferma", "avvisi", "blocca", "-", "esci"]);
        assert_eq!(texts(&l)[3..5], ["Avvisi (1)", "Blocca"]);
    }

    #[test]
    fn behind_a_shut_lock_the_menu_says_nothing_of_the_library() {
        let (lib, _dir) = library_in("fr");
        let book = reading(&lib, "Le Petit Prince", "2026-02-01");
        call(&lib, "POST", "/api/timer", json!({ "azione": "avvia", "libro_id": book }));
        call(&lib, "PUT", "/api/lock", json!({ "password": "una parola lunga" }));
        assert!(lock::close(&lib).unwrap());
        let s = seen(&lib);
        assert_eq!(s, Seen { lang: "fr".into(), shut: true, lock: true, ..Default::default() });
        let l = lines(&s);
        assert_eq!(names(&l), ["apri", "rapida", "-", "esci"]);
        assert!(!format!("{l:?}").contains("Prince"));
        // in the language of the library all the same
        assert_ne!(texts(&l)[0], "Apri Pinakes");
        // and choosing a line does nothing to the library
        let (app, _w) = program(&lib);
        for id in [format!("avvia:{book}"), "ferma".into(), "avvisi".into(), "blocca".into(), "apri".into(), "niente".into()] { pressed(app.handle(), &id); }
        call(&lib, "POST", "/api/lock/open", json!({ "password": "una parola lunga" }));
        let t = call(&lib, "GET", "/api/timer", Value::Null);
        assert!(t["cronometro"]["corre"] == true, "the timer was not stopped from the menu of a shut window: {t}");
    }

    #[test]
    fn the_lines_of_the_menu_do_what_they_say() {
        let (lib, _dir) = library_in("it");
        let book = reading(&lib, "Il barone rampante", "2026-02-01");
        let (app, _w) = program(&lib);
        pressed(app.handle(), &format!("avvia:{book}"));
        let t = call(&lib, "GET", "/api/timer", Value::Null);
        assert!(t["cronometro"]["libro"]["id"] == book && t["cronometro"]["corre"] == true, "{t}");
        // «Ferma» stops the count; the window asks where one got to, and the timer waits for it
        pressed(app.handle(), "ferma");
        let t = call(&lib, "GET", "/api/timer", Value::Null);
        assert!(t["cronometro"]["libro"]["id"] == book && t["cronometro"]["corre"] == false, "{t}");
        pressed(app.handle(), "avvisi");
        pressed(app.handle(), "apri");
        // «Blocca» with no lock shuts nothing; with one, the window is shut
        pressed(app.handle(), "blocca");
        assert!(!lock::shut(&lib));
        call(&lib, "PUT", "/api/lock", json!({ "password": "una parola lunga" }));
        pressed(app.handle(), "blocca");
        assert!(lock::shut(&lib));
    }

    #[test]
    fn the_menu_is_in_every_language() {
        let full = Seen { clock: None, reading: Some((1, "X".into())), notices: 2, lock: true, ..Default::default() };
        let it = texts(&lines(&Seen { lang: "it".into(), ..full.clone() })).into_iter().map(String::from).collect::<Vec<_>>();
        let timer = texts(&lines(&Seen { lang: "it".into(), clock: Some(5), ..full.clone() }))[2].to_string();
        for l in &pinakes_core::words::LANGS[1..] {
            let s = Seen { lang: l.to_string(), ..full.clone() };
            for (a, b) in texts(&lines(&s)).iter().zip(&it) { assert_ne!(a, b, "{l}: {b}"); }
            let t = texts(&lines(&Seen { clock: Some(5), ..s.clone() }))[2].to_string();
            assert!(t != timer && t.contains('5') && !t.contains("{n}"), "{l}: {t}");
            let l2 = lines(&s);
            assert!(texts(&l2)[2].contains('X') && texts(&l2)[3].contains('2') && !format!("{l2:?}").contains('{'), "{l}: {l2:?}");
        }
    }

    #[test]
    fn a_long_title_does_not_make_a_wide_menu() {
        let t = title(&"Parola ".repeat(20));
        assert!(t.chars().count() == 48 && t.ends_with('…'), "{t:?}");
        assert_eq!(title("Corto"), "Corto");
        assert_eq!(title("è"), "è");
    }

    /// Without an icon the window closes and the program ends, as it always did: whatever the person chose, whatever
    /// the word at the start. No icon is made on a window nobody sees, so this is the case of every failure.
    #[test]
    fn without_an_icon_in_sight_the_program_never_stays_hidden() {
        let (lib, _dir) = library_in("it");
        call(&lib, "PUT", "/api/settings", json!({ "icona_barra": "1", "resta_aperto": "1" }));
        let (app, _w) = program(&lib);
        assert!(!there(app.handle()) && !stays(app.handle()));
        assert!(!starts_hidden(app.handle(), &[HIDDEN.to_string()]));
        // before the library is there, too
        let bare = mock_builder().build(mock_context(noop_assets())).unwrap();
        assert!(!stays(bare.handle()) && !starts_hidden(bare.handle(), &[HIDDEN.to_string()]));
        apply(bare.handle());
        refresh(bare.handle());
        pressed(bare.handle(), "apri");
    }

    #[test]
    fn the_library_of_the_icon_is_looked_for_before_it_is_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!indicator_there(&[], ""));
        assert!(!indicator_there(&[dir.path().into()], "libgtk-3.so.0 (libc6,x86-64) => /lib/x86_64-linux-gnu/libgtk-3.so.0"));
        assert!(indicator_there(&[], "\tlibayatana-appindicator3.so.1 (libc6,x86-64) => /lib/x86_64-linux-gnu/libayatana-appindicator3.so.1"));
        assert!(indicator_there(&[], "libappindicator3.so.1 (libc6,x86-64) => /usr/lib64/libappindicator3.so.1"));
        // an AppImage brings it in a folder of its own
        std::fs::write(dir.path().join("libayatana-appindicator3.so.1"), b"").unwrap();
        assert!(indicator_there(&[dir.path().into()], ""));
        // what the desktop answers about who shows the icons
        assert!(host_said("(<true>,)\n") && !host_said("(<false>,)\n") && !host_said(""));
    }

    #[test]
    fn the_sign_of_the_icon_is_a_square_of_black_and_nothing() {
        assert_eq!(SIGN.len(), 66 * 66 * 4);
        assert!(SIGN.chunks(4).all(|p| p[..3] == [0, 0, 0]), "a template is black: the bar gives it its colour");
        let drawn = SIGN.chunks(4).filter(|p| p[3] > 128).count();
        assert!((300..3000).contains(&drawn), "{drawn}");
    }

    /// «Apri all'accesso» asked for real, to the system this runs on: what it is given, and that turning it off takes it
    /// away. It writes among the programs that open at login of who runs it, so it runs only when asked for by name
    /// and with a home made for it: `HOME=<a new folder> PINAKES_PROVA_ACCESSO=1 <this program of tests> --ignored the_entry_of_the_login`.
    #[test]
    #[ignore = "writes among the programs that open at login: only with a home made for it"]
    fn the_entry_of_the_login_is_written_and_taken_away() {
        if std::env::var_os("PINAKES_PROVA_ACCESSO").is_none() { return; }
        let app = mock_builder().plugin(tauri_plugin_autostart::Builder::new().arg(HIDDEN).app_name(login_name()).build()).build(mock_context(noop_assets())).unwrap();
        let h = app.handle();
        assert_eq!(login(h), Some(false), "nothing is there before");
        set_login(h, true).unwrap();
        assert_eq!(login(h), Some(true));
        #[cfg(target_os = "macos")]
        let file = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/LaunchAgents").join(format!("{}.plist", login_name()));
        #[cfg(target_os = "macos")]
        {
            let text = std::fs::read_to_string(&file).unwrap();
            println!("{}\n{text}", file.display());
            let me = std::env::current_exe().unwrap().canonicalize().unwrap();
            assert!(text.contains(&format!("<string>{}</string>", me.display())) && text.contains(&format!("<string>{HIDDEN}</string>")) && text.contains("<key>RunAtLoad</key>"), "{text}");
            assert!(text.contains(&format!("<key>Label</key>\n  <string>{}</string>", login_name())), "{text}");
        }
        set_login(h, false).unwrap();
        assert_eq!(login(h), Some(false));
        #[cfg(target_os = "macos")]
        assert!(!file.exists(), "turned off, the file is gone");
        // off twice is still off
        assert!(set_login(h, false).is_ok() && login(h) == Some(false));
    }

    #[test]
    fn the_small_window_closes_itself_and_no_other() {
        let (lib, _dir) = library_in("it");
        let (app, main) = program(&lib);
        quick_close(main.clone());
        assert!(app.get_webview_window("main").is_some());
        // a page is an address of the pages, or nothing happens
        show_main(app.handle().clone(), "/avvisi".into());
        show_main(app.handle().clone(), "javascript:alert(1)".into());
        assert_eq!(login_name(), if cfg!(target_os = "macos") { "it.fabiodalez.pinakes.desktop" } else { "Pinakes Desktop" });
        // with no entry of the login to ask, nothing is known and nothing is written
        assert!(login(app.handle()).is_none() && set_login(app.handle(), true).is_err());
        let s = state(app.handle());
        assert!(s["icon"] == false && s["sight"] == false && s["login"].is_null(), "{s}");
    }
}
