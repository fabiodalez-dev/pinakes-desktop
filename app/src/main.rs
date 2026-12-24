#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop shell. It opens no network port: the interface talks to the library through
//! Tauri commands, and covers are read through a private protocol.
use pinakes_core::{App, Reply, Req};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{ipc::{InvokeBody, Request}, http, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

type Lib<'a> = State<'a, Arc<App>>;

fn answer(r: Reply) -> Value {
    match r {
        Reply::Json(status, body) => json!({ "status": status, "body": body }),
        Reply::File { .. } => json!({ "status": 400, "body": { "error": "file" } }),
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
        Reply::Json(_, v) => Err(v["error"].as_str().unwrap_or("export").to_string()),
    }
}

/// Opens a web page in the system browser; nothing but http(s) is accepted.
#[tauri::command]
fn open_link(app: tauri::AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("url".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol("cover", |ctx, req, responder| {
            let lib = ctx.app_handle().state::<Arc<App>>().inner().clone();
            let path = format!("/api/covers{}", req.uri().path_and_query().map(|p| p.as_str()).unwrap_or(""));
            std::thread::spawn(move || {
                let r = match lib.handle(Req::new("GET", &path, vec![])) {
                    Reply::File { mime, bytes, .. } => http::Response::builder().header("Content-Type", mime).body(bytes),
                    _ => http::Response::builder().status(404).body(vec![]),
                };
                responder.respond(r.unwrap());
            });
        })
        .setup(|app| {
            let dir: std::path::PathBuf = match std::env::var_os("PINAKES_DATA_DIR") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            match App::open(&dir) {
                Ok(lib) => {
                    app.manage(Arc::new(lib));
                }
                // without its library the window has nothing to show: say why and leave
                Err(e) => {
                    if let Some(w) = app.get_webview_window("main") {
                        let _ = w.hide();
                    }
                    let text = format!("{e}\n\n{}", dir.display());
                    app.dialog().message(text).title("Pinakes Desktop").kind(MessageDialogKind::Error).show(|_| std::process::exit(1));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api, upload, save, open_link])
        .run(tauri::generate_context!())
        .expect("Pinakes Desktop could not start");
}
