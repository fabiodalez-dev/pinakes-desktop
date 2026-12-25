//! The library from a terminal.
use pinakes_core::{cli, scrape::Recorded, App};

fn library() -> (App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    (App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap(), dir)
}
fn run(app: &App, l: &[&str]) -> Result<String, String> {
    cli::run(app, &l.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|b| String::from_utf8(b).unwrap()).map_err(|e| e.msg)
}

#[test]
fn an_item_is_added_found_and_taken_out() {
    let (app, dir) = library();
    let s = run(&app, &["add", "--title", "Le città invisibili", "--author", "Italo Calvino", "--year", "1972"]).unwrap();
    assert_eq!(s, "1\tLe città invisibili\tItalo Calvino\t1972\t\n");
    run(&app, &["add", "--title", "Kind of Blue", "--type", "disco"]).unwrap();
    assert_eq!(run(&app, &["search", "calvino"]).unwrap(), s);
    assert_eq!(run(&app, &["search", "niente", "così"]).unwrap(), "");
    let v: serde_json::Value = serde_json::from_str(&run(&app, &["search", "blue", "--json"]).unwrap()).unwrap();
    assert!(v[0]["tipo_media"] == "disco" && v.as_array().unwrap().len() == 1);
    let to = dir.path().join("tutto.csv");
    run(&app, &["export", to.to_str().unwrap()]).unwrap();
    assert!(std::fs::read_to_string(to).unwrap().contains("Le città invisibili"));
    assert!(run(&app, &["export", "-", "--format", "json"]).unwrap().contains("Kind of Blue"));
}

#[test]
fn a_code_is_looked_up_once_and_a_mistake_is_said() {
    let (app, _dir) = library();
    let s = run(&app, &["add", "9788806219352"]).unwrap();
    assert!(s.starts_with("1\t") && s.split('\t').nth(1).is_some_and(|t| !t.is_empty()), "{s}");
    assert!(run(&app, &["add", "9788806219352"]).unwrap_err().contains("Hai già"));
    for l in [&["search"][..], &["add"], &["add", "--titel", "x"], &["export"], &["export", "x", "--format", "doc"], &["search", "x", "--title", "y"], &["add", "--title"]] { assert!(run(&app, l).is_err(), "{l:?}"); }
    let has = |l: &[&str]| cli::meant(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(has(&["search", "x"]) && has(&["--help"]) && !has(&[]) && !has(&["-psn_0_1234"]) && !has(&["/tmp/file"]));
}

#[test]
fn what_is_printed_gives_no_orders_to_the_terminal() {
    let (app, _dir) = library();
    // ESC, BEL, DEL, and the C1 form of ESC [
    let bad = "Rosso\u{1b}[31m\u{7}\u{7f}\u{9b}2J";
    let b = serde_json::json!({ "titolo": bad, "autori": [{ "nome": format!("Autrice{bad}") }] });
    app.handle(pinakes_core::Req::new("POST", "/api/books", b.to_string().into_bytes()));
    // whatever the library itself lets in, also from a file made elsewhere
    app.db().execute("UPDATE main.libri SET titolo = ?", [bad]).unwrap();
    app.db().execute("UPDATE main.autori SET nome = ?", [format!("Autrice{bad}")]).unwrap();
    let clean = |s: &str| assert!(!s.chars().any(|c| c.is_control() && c != '\n' && c != '\t'), "{s:?}");
    let s = run(&app, &["search", "rosso"]).unwrap();
    assert!(s.contains("Rosso") && s.contains("Autrice") && s.lines().count() == 1, "{s:?}");
    clean(&s);
    // as data nothing is lost: it is written in code
    let j = run(&app, &["search", "rosso", "--json"]).unwrap();
    clean(&j);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&j).unwrap()[0]["titolo"], bad);
    // the whole library, and an error, on a terminal
    clean(&cli::plain(&run(&app, &["export", "-"]).unwrap()));
    assert_eq!(cli::plain("a\u{1b}]0;x\u{7}\r\nb\tc"), "a ]0;x  \nb\tc");
}
