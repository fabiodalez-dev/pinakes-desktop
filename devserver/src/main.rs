//! Serves the interface to Playwright. Never part of the shipped application.
//! pinakes-devserver <port> <data dir> <ui dir>
use pinakes_core::{App, Reply, Req};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::{path::Path, sync::Arc};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (port, data, ui) = (&a[1], &a[2], Arc::new(a[3].clone()));
    let app = Arc::new(App::open(Path::new(data)).expect("open library"));
    let pages = ui.clone();
    pinakes_core::home::attach(&app, Box::new(move |p| std::fs::read(Path::new(&*pages).join(p)).ok()));
    let server = TcpListener::bind(format!("127.0.0.1:{port}")).expect("bind");
    println!("ready http://127.0.0.1:{port}");
    // A thread for each connection and a connection for each request: a browser opens connections it does not
    // use yet, and in a pool of threads they leave a real request waiting for ever.
    for s in server.incoming().flatten() {
        let (app, ui) = (app.clone(), ui.clone());
        std::thread::spawn(move || {
            let _ = serve(s, &app, &ui); // a browser that went away is not an error
        });
    }
}

fn serve(s: TcpStream, app: &App, ui: &str) -> std::io::Result<()> {
    let mut r = BufReader::new(&s);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut first = line.split_whitespace();
    let (Some(method), Some(url)) = (first.next(), first.next()) else { return Ok(()) };
    let (mut len, mut range) = (0, String::new());
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
            if k.eq_ignore_ascii_case("range") {
                range = v.trim().into();
            }
        }
    }
    let mut body = vec![];
    r.by_ref().take(len).read_to_end(&mut body)?;
    let (status, mime, extra, bytes) = if url.starts_with("/api/") {
        match app.handle(Req::new(method, url, body)) {
            Reply::Json(s, v) => (s, "application/json".into(), String::new(), v.to_string().into_bytes()),
            Reply::File { name, mime, bytes } => (200, mime, format!("Content-Disposition: attachment; filename=\"{name}\"\r\n"), bytes),
            Reply::Disk { name, mime, path } => {
                let part = pinakes_core::digital::sent(&path, &range, u64::MAX)?;
                let mut w = &s;
                write!(w, "HTTP/1.1 {} -\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n{}Connection: close\r\n\r\n", part.status, part.len, part.head)?;
                pinakes_core::digital::pour(&path, &part, &mut w)?;
                return w.flush();
            }
        }
    } else {
        let p = url.split(['?', '#']).next().unwrap().trim_start_matches('/');
        let p = if p.is_empty() { "index.html" } else { p };
        let mime = match p.rsplit('.').next().unwrap() {
            "html" => "text/html; charset=utf-8",
            "js" => "text/javascript",
            "css" => "text/css",
            "json" => "application/json",
            "woff2" => "font/woff2",
            "svg" => "image/svg+xml",
            _ => "application/octet-stream",
        };
        match std::fs::read(Path::new(ui).join(p)) {
            Ok(b) if !p.contains("..") => (200, mime.into(), String::new(), b),
            _ => (404, "text/plain".into(), String::new(), b"not found".to_vec()),
        }
    };
    let mut w = &s;
    write!(w, "HTTP/1.1 {status} -\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", bytes.len())?;
    w.write_all(&bytes)?;
    w.flush()
}
