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
