//! Serves the interface to Playwright. Never part of the shipped application.
//! pinakes-devserver <port> <data dir> <ui dir>
use pinakes_core::{App, Reply, Req};
use std::{path::Path, sync::Arc};
use tiny_http::{Header, Response, Server};

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (port, data, ui) = (&a[1], &a[2], a[3].clone());
    let app = Arc::new(App::open(Path::new(data)).expect("open library"));
    let server = Arc::new(Server::http(format!("127.0.0.1:{port}")).expect("bind"));
    println!("ready http://127.0.0.1:{port}");
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (server, app, ui) = (server.clone(), app.clone(), ui.clone());
            std::thread::spawn(move || {
                while let Ok(mut rq) = server.recv() {
                    let mut body = vec![];
                    let _ = rq.as_reader().read_to_end(&mut body);
                    let url = rq.url().to_string();
                    if url.starts_with("/api/") {
                        let r = app.handle(Req::new(rq.method().as_str(), &url, body));
                        let _ = match r {
                            Reply::Json(s, v) => rq.respond(
                                Response::from_string(v.to_string()).with_status_code(s).with_header(header("Content-Type", "application/json")),
                            ),
                            Reply::File { name, mime, bytes } => rq.respond(
                                Response::from_data(bytes)
                                    .with_header(header("Content-Type", &mime))
                                    .with_header(header("Content-Disposition", &format!("attachment; filename=\"{name}\""))),
                            ),
                        };
                        continue;
                    }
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
                    let _ = match std::fs::read(Path::new(&ui).join(p)) {
                        Ok(b) if !p.contains("..") => rq.respond(Response::from_data(b).with_header(header("Content-Type", mime))),
                        _ => rq.respond(Response::from_string("not found").with_status_code(404)),
                    };
                }
            })
        })
        .collect();
    for t in threads {
        let _ = t.join();
    }
}
