//! Notices told to the operating system. What there is to say and when is the core's (`core/src/notices.rs`), words
//! included; here each one is handed to the system, and only what the system took is marked as told. Nothing leaves
//! while the notices are off, and a notice that does not leave is written in the log: never shown as an error.
use pinakes_core::{App, Reply, Req};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::Manager;

mod system;

/// One notice as the system gets it. `page` is where a click leads, `open` the word on its button where there is one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Note { pub title: String, pub text: String, pub page: String, pub open: String }

/// Who hands a notice to the system. The tests have one that only remembers.
pub trait Sender: Send + Sync {
    fn send(&self, n: &Note) -> Result<(), String>;
    /// For the settings: `system`, whether somebody takes notices (`ready`, or `why` not), whether they carry the name
    /// of this program (`own`), whether a click opens the page of the notice (`click`), and what is known of the
    /// permission: no system of the three lets it be read.
    fn state(&self) -> Value;
}
pub type To<'a> = tauri::State<'a, Arc<dyn Sender>>;

/// The system of this computer. Where it tells of a click on a notice, the window comes forward on the page of the notice.
pub struct Desk<R: tauri::Runtime>(pub tauri::AppHandle<R>);
impl<R: tauri::Runtime> Sender for Desk<R> {
    fn send(&self, n: &Note) -> Result<(), String> {
        let (app, page) = (self.0.clone(), n.page.clone());
        system::show(super::ID, &n.title, &n.text, &n.open, move || front(&app, &page))
    }
    fn state(&self) -> Value {
        let s = system::state(super::ID);
        // macOS and Windows let the person turn the notices of a program off and do not say so here; the desktops of Linux have no such answer to give
        let permission = if cfg!(any(target_os = "macos", windows)) { "unknown" } else { "none" };
        json!({ "system": std::env::consts::OS, "ready": s.ready, "own": s.own, "click": !cfg!(target_os = "macos"), "permission": permission, "why": s.why })
    }
}

pub(crate) fn front<R: tauri::Runtime>(app: &tauri::AppHandle<R>, page: &str) {
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = (w.unminimize(), w.show(), w.set_focus());
    // the address is the core's; written as a string of JavaScript, whatever it holds stays one
    if !page.is_empty() { let _ = w.eval(format!("location.hash = {}", json!(format!("#{page}")))); }
}

/// One round: what the core says is due goes to the system, more than a few as one. What the system did not take is
/// not marked, and is tried again at the next round. Says how many notices were told. `last` is the fault of the
/// round before, kept by who calls: the same one every few minutes would fill the log, so it is written when it changes.
///
/// Behind a shut lock the round goes on, or a program left behind its icon would never say anything; but a notice
/// carries a title and a name, and the system shows it to whoever is in front of the screen. So all that is told is
/// that there are notices, with no title, no name and no number: they are read in the window, once it is opened.
pub fn round(lib: &App, to: &dyn Sender, last: &mut String) -> usize {
    // the program's own round: the lock of the window is not before it
    let Reply::Json(200, due) = lib.own(Req::new("POST", "/api/notices/due", vec![])) else { return 0 };
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let note = |v: &Value| Note { title: s(&v["titolo"]), text: s(&v["testo"]), page: s(&v["pagina"]), open: s(&due["apri"]) };
    let all: Vec<&Value> = due["avvisi"].as_array().into_iter().flatten().collect();
    // what the system is told, and the notices it stands for
    let told: Vec<(Note, Vec<String>)> = if pinakes_core::lock::shut(lib) {
        let lang = match lib.handle(Req::new("GET", "/api/lock", vec![])) { Reply::Json(_, l) => s(&l["lingua"]), _ => String::new() };
        let t = |x: &str| super::say(&lang, x);
        let veiled = Note { title: "Pinakes Desktop".into(), text: t("Ci sono avvisi nuovi: per leggerli apri Pinakes."), page: "/avvisi".into(), open: s(&due["apri"]) };
        if all.is_empty() { vec![] } else { vec![(veiled, all.iter().map(|v| s(&v["chiave"])).collect())] }
    } else if due["insieme"].is_null() { all.iter().map(|v| (note(v), vec![s(&v["chiave"])])).collect() }
        else { vec![(note(&due["insieme"]), all.iter().map(|v| s(&v["chiave"])).collect())] };
    let mut sent = vec![];
    for (n, keys) in told {
        match to.send(&n) {
            Ok(()) => sent.extend(keys),
            Err(e) => if *last != e { lib.log(&format!("a notice did not reach the system: {e}")); *last = e; }
        }
    }
    if !sent.is_empty() {
        last.clear();
        lib.own(Req::new("POST", "/api/notices/sent", json!({ "chiavi": sent }).to_string().into_bytes()));
    }
    sent.len()
}

/// «Prova un avviso»: one goes now, with the words of the interface, and what happened comes back. It is also the
/// first one after the notices are turned on: that is when macOS asks the person whether it may show them.
#[tauri::command(async)]
pub fn notify_test(to: To<'_>, lib: super::Lib<'_>, title: String, text: String, open: String) -> Value {
    let sent = to.send(&Note { title, text, page: "/avvisi".into(), open });
    if let Err(e) = &sent { lib.log(&format!("the trial notice did not reach the system: {e}")); }
    let mut s = to.state();
    s["sent"] = json!(sent.is_ok());
    s["error"] = json!(sent.err());
    s
}

#[tauri::command(async)]
pub fn notify_state(to: To<'_>) -> Value { to.state() }

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};
    use tauri::ipc::InvokeBody;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};

    /// Remembers what it was given; refuses everything, or one title, when told to.
    #[derive(Default)]
    struct Mock { got: Mutex<Vec<Note>>, down: AtomicBool, not: Mutex<String> }
    impl Mock {
        fn got(&self) -> Vec<Note> { std::mem::take(&mut self.got.lock().unwrap()) }
    }
    impl Sender for Mock {
        fn send(&self, n: &Note) -> Result<(), String> {
            if self.down.load(Ordering::SeqCst) || *self.not.lock().unwrap() == n.title { return Err("nobody there".into()); }
            self.got.lock().unwrap().push(n.clone());
            Ok(())
        }
        fn state(&self) -> Value { json!({ "system": "prova", "ready": !self.down.load(Ordering::SeqCst), "own": true, "click": true, "permission": "none", "why": "" }) }
    }

    fn call(lib: &App, method: &str, path: &str, body: Value) -> Value {
        match lib.handle(Req::new(method, path, body.to_string().into_bytes())) { Reply::Json(s, v) => { assert!(s < 300, "{method} {path}: {s} {v}"); v } _ => panic!("{path}") }
    }
    /// A library whose notices are on at every hour, in Italian.
    fn library(on: bool) -> (App, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let lib = App::open(dir.path()).unwrap();
        call(&lib, "PUT", "/api/settings", json!({ "lingua": "it", "avvisi": if on { "1" } else { "" }, "avvisi_ora": "00:00" }));
        (lib, dir)
    }
    /// A loan that was expected years ago: late whatever day the tests run.
    fn late(lib: &App, title: &str) -> i64 {
        let book = call(lib, "POST", "/api/books", json!({ "titolo": title }))["id"].as_i64().unwrap();
        call(lib, "POST", "/api/loans", json!({ "libro_id": book, "persona": "Marta", "data_prestito": "2020-01-01", "data_scadenza": "2020-01-10" }))["id"].as_i64().unwrap()
    }
    /// The same, as the program itself would: a loan that becomes late while the window is shut.
    fn late_behind(lib: &App, title: &str) {
        let own = |path: &str, body: Value| match lib.own(Req::new("POST", path, body.to_string().into_bytes())) { Reply::Json(s, v) if s < 300 => v, _ => panic!("{path}") };
        let book = own("/api/books", json!({ "titolo": title }))["id"].as_i64().unwrap();
        own("/api/loans", json!({ "libro_id": book, "persona": "Marta", "data_prestito": "2020-01-01", "data_scadenza": "2020-01-10" }));
    }
    fn go(lib: &App, to: &Mock) -> usize { round(lib, to, &mut String::new()) }
    fn told(lib: &App) -> usize { call(lib, "GET", "/api/notices", Value::Null)["items"].as_array().unwrap().iter().filter(|v| v["inviato"] == true).count() }

    #[test]
    fn nothing_leaves_while_the_notices_are_off() {
        let (lib, _dir) = library(false);
        late(&lib, "Uno");
        let to = Mock::default();
        assert_eq!(go(&lib, &to), 0);
        assert!(to.got().is_empty() && told(&lib) == 0);
        // turned on, the same round tells it
        call(&lib, "PUT", "/api/settings", json!({ "avvisi": "1" }));
        assert_eq!(go(&lib, &to), 1);
        assert_eq!(to.got().len(), 1);
    }

    #[test]
    fn each_one_goes_once_and_more_than_three_go_as_one() {
        let (lib, _dir) = library(true);
        let to = Mock::default();
        let (a, _b) = (late(&lib, "Uno"), late(&lib, "Due"));
        assert_eq!(go(&lib, &to), 2);
        let got = to.got();
        assert_eq!(got[0], Note { title: "Uno".into(), text: "In prestito a Marta: scaduto il 10/01/2020.".into(), page: format!("/prestiti/{a}"), open: "Apri".into() });
        assert_eq!(got[1].title, "Due");
        assert!(go(&lib, &to) == 0 && to.got().is_empty(), "what was told is not told again");
        for t in ["Tre", "Quattro", "Cinque", "Sei"] { late(&lib, t); }
        assert_eq!(go(&lib, &to), 4);
        assert_eq!(to.got(), [Note { title: "Avvisi: 4".into(), text: "Tre · Quattro · Cinque · …".into(), page: "/avvisi".into(), open: "Apri".into() }]);
        assert!(go(&lib, &to) == 0 && told(&lib) == 6);
    }

    #[test]
    fn behind_a_shut_lock_the_system_is_told_no_title() {
        let (lib, _dir) = library(true);
        let to = Mock::default();
        late(&lib, "Titolo da non dire");
        late(&lib, "Un altro da non dire");
        call(&lib, "PUT", "/api/lock", json!({ "password": "una parola lunga" }));
        assert!(pinakes_core::lock::close(&lib).unwrap());
        assert_eq!(go(&lib, &to), 2, "both are told, as one");
        // no title, no name of who has the book, not even how many
        assert_eq!(to.got(), [Note { title: "Pinakes Desktop".into(), text: "Ci sono avvisi nuovi: per leggerli apri Pinakes.".into(), page: "/avvisi".into(), open: "Apri".into() }]);
        assert!(go(&lib, &to) == 0 && to.got().is_empty(), "and once");
        // one alone is veiled as well; in the language of the library
        late_behind(&lib, "Il terzo");
        lib.own(Req::new("PUT", "/api/settings", br#"{"lingua":"en"}"#.to_vec()));
        assert_eq!(go(&lib, &to), 1);
        let got = to.got();
        assert!(got.len() == 1 && got[0].title == "Pinakes Desktop" && !got[0].text.contains("avvisi") && !format!("{got:?}").contains("terzo") && !format!("{got:?}").contains("Marta"), "{got:?}");
        // what the system could not take is not marked, shut or not
        late_behind(&lib, "Il quarto");
        to.down.store(true, Ordering::SeqCst);
        assert_eq!(go(&lib, &to), 0);
        to.down.store(false, Ordering::SeqCst);
        // opened, the window has them all to read, and the system is told as always
        call(&lib, "POST", "/api/lock/open", json!({ "password": "una parola lunga" }));
        assert_eq!(told(&lib), 3);
        assert_eq!(go(&lib, &to), 1);
        assert_eq!(to.got()[0].title, "Il quarto");
        // with the notices off, a shut window says nothing at all
        let (lib, _dir) = library(false);
        late(&lib, "Uno");
        call(&lib, "PUT", "/api/lock", json!({ "password": "una parola lunga" }));
        pinakes_core::lock::close(&lib).unwrap();
        assert!(go(&lib, &to) == 0 && to.got().is_empty());
    }

    #[test]
    fn what_the_system_did_not_take_is_tried_again() {
        let (lib, dir) = library(true);
        let to = Mock::default();
        late(&lib, "Uno");
        late(&lib, "Due");
        to.down.store(true, Ordering::SeqCst);
        let mut last = String::new();
        assert!(round(&lib, &to, &mut last) == 0 && round(&lib, &to, &mut last) == 0 && told(&lib) == 0, "nothing is marked that did not leave");
        let log = || std::fs::read_to_string(dir.path().join("pinakes.log")).unwrap_or_default().matches("a notice did not reach the system: nobody there").count();
        assert_eq!(log(), 1, "said in the log, and once");
        // one of the two leaves: only that one is marked, the other waits for the next round
        to.down.store(false, Ordering::SeqCst);
        *to.not.lock().unwrap() = "Due".into();
        assert!(go(&lib, &to) == 1 && told(&lib) == 1 && to.got()[0].title == "Uno");
        to.not.lock().unwrap().clear();
        assert!(go(&lib, &to) == 1 && told(&lib) == 2 && to.got()[0].title == "Due");
    }

    /// The two commands on a window that nobody sees, with a system that only remembers.
    #[test]
    fn the_trial_says_what_happened() {
        let (lib, dir) = library(false);
        let app = mock_builder().invoke_handler(tauri::generate_handler![notify_test, notify_state]).build(mock_context(noop_assets())).unwrap();
        let to = Arc::new(Mock::default());
        app.manage(Arc::new(lib));
        app.manage::<Arc<dyn Sender>>(to.clone());
        let w: tauri::WebviewWindow<MockRuntime> = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        let ask = |cmd: &str, body: Value| -> Value {
            let url = if cfg!(any(windows, target_os = "android")) { "http://tauri.localhost" } else { "tauri://localhost" };
            get_ipc_response(&w, tauri::webview::InvokeRequest { cmd: cmd.into(), callback: tauri::ipc::CallbackFn(0), error: tauri::ipc::CallbackFn(1), url: url.parse().unwrap(), body: InvokeBody::Json(body), headers: Default::default(), invoke_key: INVOKE_KEY.into() })
                .map(|b| b.deserialize::<Value>().unwrap()).unwrap()
        };
        assert_eq!(ask("notify_state", json!({})), json!({ "system": "prova", "ready": true, "own": true, "click": true, "permission": "none", "why": "" }));
        // the trial does not wait for the notices to be on: it is how one sees what they look like
        let words = json!({ "title": "Avviso di prova", "text": "Gli avvisi arrivano qui.", "open": "Apri" });
        let v = ask("notify_test", words.clone());
        assert!(v["sent"] == true && v["error"].is_null() && v["ready"] == true, "{v}");
        assert_eq!(to.got(), [Note { title: "Avviso di prova".into(), text: "Gli avvisi arrivano qui.".into(), page: "/avvisi".into(), open: "Apri".into() }]);
        to.down.store(true, Ordering::SeqCst);
        let v = ask("notify_test", words);
        assert!(v["sent"] == false && v["error"] == "nobody there" && v["ready"] == false, "{v}");
        assert!(std::fs::read_to_string(dir.path().join("pinakes.log")).unwrap().contains("the trial notice did not reach the system: nobody there"));
    }

    /// The address of a notice is written into the page as a string: nothing in it can become a command.
    #[test]
    fn a_click_opens_the_page_and_nothing_else() {
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        let _w: tauri::WebviewWindow<MockRuntime> = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        front(app.handle(), "/prestiti/3");
        front(app.handle(), "\"; alert(1); \"");
        assert_eq!(json!(format!("#{}", "\"; alert(1); \"")).to_string(), r##""#\"; alert(1); \"""##);
    }
}
