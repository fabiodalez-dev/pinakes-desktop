//! The addresses the program answers to, for the tests that try them all.
use std::collections::BTreeSet;

/// The addresses the tables of the routes know, read from the source: one added tomorrow is tried without anybody
/// remembering it here. `id` and the like become a number; a table that begins further on takes what stands before it.
pub fn table() -> BTreeSet<(String, String)> {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let arm = regex::Regex::new(r#"\((?P<m>"[A-Z]+"(?:\s*\|\s*"[A-Z]+")*|m|_),\s*\[(?P<p>[^\]]*)\]"#).unwrap();
    let below = regex::Regex::new(r#"\[(?P<p>[^\]]*?),?\s*rest @ \.\.\]\)[^\n]*?(?P<f>\w+)::route\("#).unwrap();
    let piece = |s: &str| -> Option<String> {
        let s = s.trim();
        if s.is_empty() || s.contains("..") { return None; }
        Some(match s.split('"').nth(1) { Some(word) => word.to_string(), None => "1".into() })
    };
    let path = |p: &str| p.split(',').map_while(piece).collect::<Vec<_>>().join("/");
    let routes = std::fs::read_to_string(src.join("routes.rs")).unwrap();
    // the tables kept in other files, with the pieces of the address that lead to them
    let mut under: Vec<(String, String)> = below.captures_iter(&routes).map(|c| (format!("{}.rs", &c["f"]), path(&c["p"]))).collect();
    under.push(("routes.rs".into(), String::new()));
    let mut all = BTreeSet::new();
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&src).unwrap().flatten().map(|f| f.path()).collect();
    files.extend(std::fs::read_dir(src.join("routes")).unwrap().flatten().map(|f| f.path()));
    for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(f).unwrap();
        let before: Vec<&str> = under.iter().filter(|u| u.0 == name).map(|u| u.1.as_str()).collect();
        for c in arm.captures_iter(&text) {
            let methods: Vec<&str> = if c["m"].starts_with('"') { c["m"].split('"').filter(|x| x.chars().all(|l| l.is_ascii_uppercase()) && !x.is_empty()).collect() } else { vec!["GET", "POST", "PUT", "DELETE"] };
            for b in if before.is_empty() { vec![""] } else { before.clone() } {
                let p = [b, &path(&c["p"])].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("/");
                for m in &methods { all.insert((m.to_string(), p.clone())); }
            }
        }
    }
    all
}
