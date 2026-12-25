//! Periodicals going out and coming in: citations, RIS, KBART, and the CSV of mastheads, issues and articles.
use crate::{catalog::rows, emeroteca::{self as em, bad, holdings, int}, exchange, names, text, Error, Req, Res};
use chrono::NaiveDate;
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Map, Value};

// ---- citations ---------------------------------------------------------------

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn line(v: &str) -> String { text::collapse(v) }
/// The people who wrote it, "Eco, Umberto".
fn writers(v: &Value) -> Vec<String> {
    v["autori"].as_array().into_iter().flatten().filter(|a| ["principale", "co-autore"].contains(&s(a, "ruolo"))).map(|a| names::invert(s(a, "nome"))).collect()
}
/// "Eco, Umberto" -> "Eco, U."
fn short(n: &str, gap: &str) -> String {
    let Some((last, first)) = n.split_once(',') else { return n.into() };
    let i: Vec<String> = first.split([' ', '.']).filter(|w| !w.is_empty()).map(|w| w.split('-').filter_map(|p| p.chars().next()).map(|c| format!("{c}.")).collect::<Vec<_>>().join("-")).collect();
    if i.is_empty() { last.into() } else { format!("{last}, {}", i.join(gap)) }
}
fn straight(n: &str) -> String { n.split_once(',').map_or(n.into(), |(l, f)| line(&format!("{f} {l}"))) }
fn join(l: &[String], last: &str, pair: &str) -> String {
    match l { [] => String::new(), [a] => a.clone(), [a, b] => format!("{a}{pair}{b}"), [all @ .., z] => format!("{}{last}{z}", all.join(", ")) }
}
/// Ends a sentence once.
fn stop(t: &str) -> String { if t.ends_with(['.', '?', '!', '…']) { t.into() } else { format!("{t}.") } }
fn span(v: &Value) -> (String, String) {
    let p = line(s(v, "pagine"));
    match re!(r"\A(\w+)\s*[-–—]\s*(\w+)\z").captures(&p) { Some(m) => (m[1].into(), m[2].into()), None => (p, String::new()) }
}

/// How the article is quoted, in the four styles asked for most.
pub fn citations(v: &Value) -> Value {
    let w = writers(v);
    let title = [s(v, "titolo"), s(v, "sottotitolo")].iter().filter(|x| !x.is_empty()).map(|x| line(x)).collect::<Vec<_>>().join(": ");
    let (place, vol, no) = (line(s(v, "testata")), line(s(v, "di_volume")), line(s(v, "di_numero")));
    let year = v["di_anno"].as_i64().map(|y| y.to_string());
    let (a, z) = span(v);
    let pages = if z.is_empty() { a.clone() } else { format!("{a}–{z}") };
    let pp = |many: &str, single: &str| if pages.is_empty() { String::new() } else { format!("{}{pages}", if z.is_empty() && !pages.contains(',') { single } else { many }) };
    let doi = s(v, "doi");
    let web = if doi.is_empty() { String::new() } else { format!(" https://doi.org/{doi}") };
    let ends = |parts: Vec<String>| { let l: Vec<String> = parts.into_iter().filter(|x| !x.is_empty()).collect(); if l.is_empty() { String::new() } else { stop(&l.join(", ")) } };
    let some = |t: &str, f: &dyn Fn(&str) -> String| if t.is_empty() { String::new() } else { f(t) };
    let y = |none: &str| year.clone().unwrap_or(none.into());

    let short_ = |g: &str| w.iter().map(|n| short(n, g)).collect::<Vec<_>>();
    let volume = if vol.is_empty() { no.clone() } else { format!("{vol}{}", some(&no, &|n| format!("({n})"))) };
    let head = join(&short_(" "), ", & ", ", & ");
    let apa = if head.is_empty() { format!("{} ({}).", stop(&title), y("n.d.")) } else { format!("{head} ({}). {}", y("n.d."), stop(&title)) };
    let apa = format!("{apa} {}{web}", ends(vec![place.clone(), volume.clone(), pages.clone()]));

    let head = join(&short_(""), " and ", " and ");
    let harvard = if head.is_empty() { format!("{} ({})", stop(&title), y("no date")) } else { format!("{head} ({}) '{}'", y("no date"), title.trim_end_matches('.')) };
    let harvard = format!("{harvard}, {}{}", ends(vec![place.clone(), if vol.is_empty() { some(&no, &|n| format!("({n})")) } else { volume.clone() }, pp("pp. ", "p. ")]), if doi.is_empty() { String::new() } else { format!(" doi:{doi}") });

    let natural: Vec<String> = w.iter().enumerate().map(|(i, n)| if i == 0 { n.clone() } else { straight(n) }).collect();
    let head = join(&natural, ", and ", ", and ");
    let quoted = format!("“{}”", stop(&title));
    let lead = if head.is_empty() { format!("{quoted} {}", stop(&y("n.d."))) } else { format!("{} {} {quoted}", stop(&head), stop(&y("n.d."))) };
    let chicago = format!("{lead} {}{web}", stop(&format!("{}{}", [place.clone(), if vol.is_empty() { some(&no, &|n| format!("no. {n}")) } else { format!("{vol}{}", some(&no, &|n| format!(" ({n})"))) }].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" "), some(&pages, &|p| format!(": {p}")))));

    let head = match &natural[..] { [] => String::new(), [a] => a.clone(), [a, b] => format!("{a}, and {b}"), [a, ..] => format!("{a}, et al") };
    let mla = format!("{}{quoted} {}{web}", some(&head, &|h| format!("{} ", stop(h))), ends(vec![place, some(&vol, &|x| format!("vol. {x}")), some(&no, &|x| format!("no. {x}")), year.unwrap_or_default(), pp("pp. ", "p. ")]));
    json!([("APA", apa), ("Chicago", chicago), ("Harvard", harvard), ("MLA", mla)].map(|(k, t)| json!({ "stile": k, "testo": line(&t).trim_end_matches([',', ' ']) })))
}

/// The form Zotero, Mendeley and EndNote read.
pub fn ris(l: &[Value]) -> Vec<u8> {
    let mut out = String::new();
    for v in l {
        // a value never holds a line of its own: it would be read as another field
        let mut put = |k: &str, t: &str| { let t = line(t); if !t.is_empty() { out.push_str(&format!("{k}  - {t}\r\n")); } };
        put("TY", match s(v, "di_tipo") { "giornale" => "NEWS", "magazine" => "MGZN", _ if s(v, "testata").is_empty() => "GEN", _ => "JOUR" });
        for w in writers(v) { put("AU", &w); }
        for a in v["autori"].as_array().into_iter().flatten() { match s(a, "ruolo") { "curatore" => put("ED", &names::invert(s(a, "nome"))), "traduttore" => put("A4", &names::invert(s(a, "nome"))), _ => {} } }
        let (a, z) = span(v);
        for (k, t) in [("TI", "titolo"), ("ST", "sottotitolo"), ("JF", "testata"), ("VL", "di_volume"), ("IS", "di_numero")] { put(k, s(v, t)); }
        put("SP", &a);
        put("EP", &z);
        if let Some(y) = v["di_anno"].as_i64() { put("PY", &y.to_string()); }
        if let Ok(d) = NaiveDate::parse_from_str(s(v, "uscito"), "%Y-%m-%d") { put("DA", &d.format("%Y/%m/%d/").to_string()); }
        put("SN", s(v, "di_issn"));
        put("CY", s(v, "di_luogo"));
        put("DO", s(v, "doi"));
        for k in s(v, "parole_chiave").split([',', ';']) { put("KW", k); }
        for (k, t) in [("AB", "abstract"), ("LA", "lingua"), ("UR", "url")] { put(k, s(v, t)); }
        out.push_str("ER  - \r\n\r\n");
    }
    out.into_bytes()
}

// ---- out ---------------------------------------------------------------------

const MASTHEADS: [&str; 26] = ["titolo", "sottotitolo", "issn", "e_issn", "issn_l", "codice_base", "tipo", "periodicita", "stato", "editori", "lingua", "luogo", "direttore", "crediti", "registrazione", "anno_inizio", "anno_fine", "continua", "supplemento_a", "genere", "classificazione_dewey", "parole_chiave", "descrizione", "sito_web", "prezzo_copertina", "note_private"];
const ISSUES: [&str; 23] = ["testata", "issn", "anno", "volume", "serie", "rilegata", "numero", "progressivo", "titolo", "tipo", "supplementi", "data_copertina", "data_pubblicazione", "pagine", "codice", "inventario", "stato", "condizione", "acquisizione", "prezzo", "posizione", "prestato_a", "note_private"];
const ARTICLES: [&str; 17] = ["titolo", "sottotitolo", "tipo", "autori", "testata", "issn", "anno", "data", "volume", "numero", "pagine", "lingua", "doi", "url", "parole_chiave", "abstract", "note_private"];
const KBART: [&str; 25] = ["publication_title", "print_identifier", "online_identifier", "date_first_issue_online", "num_first_vol_online", "num_first_issue_online", "date_last_issue_online", "num_last_vol_online", "num_last_issue_online", "title_url", "first_author", "title_id", "embargo_info", "coverage_depth", "notes", "publisher_name",
    "publication_type", "date_monograph_published_print", "date_monograph_published_online", "monograph_volume", "monograph_edition", "first_editor", "parent_publication_title_id", "preceding_publication_title_id", "access_type"];

fn cell(v: &Value) -> String { match v { Value::Null => String::new(), Value::String(s) => s.clone(), v => v.to_string() } }
fn cells(head: &[&str], l: &[Value]) -> Vec<Vec<String>> { l.iter().map(|v| head.iter().map(|k| cell(&v[*k])).collect()).collect() }

pub fn export(c: &Connection, what: &str) -> Res<(&'static str, &'static str, Vec<u8>)> {
    let csv = |name, head: &[&str], l: Vec<Value>| Ok((name, "text/csv", exchange::write(b',', head, cells(head, &l))?));
    match what {
        "testate" => csv("testate.csv", &MASTHEADS, rows(c, "SELECT t.*, (SELECT titolo FROM emeroteca_testate WHERE id = t.precedente_id) AS continua, (SELECT titolo FROM emeroteca_testate WHERE id = t.supplemento_di) AS supplemento_a, g.nome AS genere, \
            (SELECT group_concat(nome, '; ') FROM (SELECT e.nome FROM editori e JOIN emeroteca_testate_editori j ON j.editore_id = e.id WHERE j.testata_id = t.id ORDER BY j.ordine)) AS editori FROM emeroteca_testate t LEFT JOIN generi g ON g.id = t.genere_id ORDER BY in_ordine(t.titolo), t.id", &[])?),
        "fascicoli" => csv("fascicoli.csv", &ISSUES, rows(c, "SELECT f.*, t.titolo AS testata, t.issn, a.anno, a.volume, a.serie, a.rilegata, p.percorso AS posizione FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id JOIN emeroteca_testate t ON t.id = a.testata_id LEFT JOIN posizioni p ON p.id = f.posizione_id \
            ORDER BY in_ordine(t.titolo), t.id, a.anno, a.volume, CAST(f.numero AS INTEGER), f.numero, f.id", &[])?),
        "articoli" => {
            let mut l = em::articles(c, &Req::new("GET", "", vec![]), true)?["items"].as_array().cloned().unwrap_or_default();
            for v in &mut l {
                v["autori"] = json!(v["autori"].as_array().into_iter().flatten().map(|a| s(a, "nome")).collect::<Vec<_>>().join("; "));
                for (k, from) in [("issn", "di_issn"), ("anno", "di_anno"), ("volume", "di_volume"), ("numero", "di_numero")] { v[k] = v[from].clone(); }
            }
            csv("articoli.csv", &ARTICLES, l)
        }
        "kbart" => {
            let mut out = KBART.join("\t") + "\n";
            for t in rows(c, "SELECT t.*, (SELECT e.nome FROM editori e JOIN emeroteca_testate_editori j ON j.editore_id = e.id WHERE j.testata_id = t.id ORDER BY j.ordine LIMIT 1) AS editore FROM emeroteca_testate t ORDER BY in_ordine(t.titolo), t.id", &[])? {
                let l = rows(c, "SELECT a.anno, a.volume, f.numero, f.stato IN ('posseduto', 'prestato') AS qui, f.stato IN ('mancante', 'smarrito', 'reclamato') AS via FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = ? ORDER BY a.anno, a.volume, f.numero = '', CAST(f.numero AS INTEGER), f.numero", &[int(t["id"].as_i64().unwrap_or(0))])?;
                // the first and the last are told by a number, unless none has one
                let all: Vec<&Value> = l.iter().filter(|x| x["qui"] == 1).collect();
                let numbered: Vec<&Value> = all.iter().filter(|x| x["numero"] != "").copied().collect();
                let here = if numbered.is_empty() { all } else { numbered };
                let mut notes: Vec<String> = vec![];
                for y in l.chunk_by(|a, b| a["anno"] == b["anno"] && a["volume"] == b["volume"]) {
                    let h = holdings(&y.iter().filter(|x| x["qui"] == 1 || x["via"] == 1).map(|x| (cell(&x["numero"]), x["qui"] == 1)).collect::<Vec<_>>());
                    if !h.is_empty() { notes.push(format!("{}: {h}", y[0]["anno"])); }
                }
                let at = |x: Option<&&Value>, k: &str| x.map_or(String::new(), |x| cell(&x[k]));
                let id = |v: &Value| v.as_i64().map_or(String::new(), |i| format!("testata-{i}"));
                let (a, z) = (here.first(), here.last());
                let r = [cell(&t["titolo"]), cell(&t["issn"]), cell(&t["e_issn"]), at(a, "anno"), at(a, "volume"), at(a, "numero"), at(z, "anno"), at(z, "volume"), at(z, "numero"), cell(&t["sito_web"]), String::new(), id(&t["id"]), String::new(), "print".into(), notes.join(" | "), cell(&t["editore"]), "serial".into(),
                    String::new(), String::new(), String::new(), String::new(), String::new(), id(&t["supplemento_di"]), id(&t["precedente_id"]), String::new()];
                out += &(r.iter().map(|x| exchange::escape_formula(&line(x))).collect::<Vec<_>>().join("\t") + "\n");
            }
            Ok(("emeroteca-kbart.txt", "text/tab-separated-values", out.into_bytes()))
        }
        _ => Err(bad("Valore non valido.", "cosa")),
    }
}

// ---- in ----------------------------------------------------------------------

/// The names other programs give to the columns, Pinakes web among them.
const ALIASES: &[(&str, &[&str])] = &[
    ("titolo", &["title", "publication_title", "titolo_fascicolo"]), ("sottotitolo", &["subtitle"]), ("autori", &["authors", "author", "autore"]), ("testata", &["container_title", "journal_title", "contenitore_titolo", "contenitore", "journal", "rivista"]), ("issn", &["print_identifier"]), ("e_issn", &["online_identifier", "eissn"]),
    ("codice_base", &["barcode_base"]), ("periodicita", &["periodicità", "frequency", "frequenza"]), ("stato", &["stato_raccolta", "status"]), ("editori", &["editore", "publisher", "publishers", "publisher_name"]), ("lingua", &["language"]), ("luogo", &["luogo_pubblicazione", "place"]), ("direttore", &["direttore_responsabile", "editor"]),
    ("registrazione", &["registrazione_tribunale"]), ("anno", &["year", "anno_pubblicazione"]), ("data", &["date", "data_pubblicazione_testo"]), ("numero", &["issue", "number"]), ("progressivo", &["numero_progressivo"]), ("pagine", &["pages"]), ("url", &["link", "risorsa_url"]), ("parole_chiave", &["keywords"]), ("tipo", &["tipo_contributo", "type"]),
    ("codice", &["barcode"]), ("inventario", &["numero_inventario"]), ("posizione", &["collocazione", "shelf"]), ("sito_web", &["website", "title_url"]), ("note_private", &["note", "notes"]), ("genere", &["genre"]), ("classificazione_dewey", &["dewey"]), ("descrizione", &["description"]), ("prezzo", &["price"]),
];
const LARGE: usize = 20 * 1024 * 1024;
const ROWS: usize = 50_000;

/// The masthead a row speaks of, by its ISSN or else by its name.
fn masthead(c: &Connection, issn: &str, title: &str) -> Res<Option<i64>> {
    let issn = em::issn(issn);
    if let Some(i) = &issn { if let Some(x) = rows(c, "SELECT id FROM emeroteca_testate WHERE issn = ?1 OR e_issn = ?1", &[Sql::Text(i.clone())])?.pop() { return Ok(x["id"].as_i64()); } }
    // the same name with another ISSN is another masthead
    Ok(rows(c, "SELECT id, issn FROM emeroteca_testate WHERE piega(titolo) = ? ORDER BY id", &[Sql::Text(text::fold(text::trim(title)))])?.into_iter().find(|x| issn.is_none() || x["issn"].is_null()).and_then(|x| x["id"].as_i64()))
}

/// Reads a CSV. An empty cell never erases what the library already knows. Unless `run`, it only says what it would do.
pub fn import(c: &Connection, what: &str, body: &[u8], run: bool) -> Res<Value> {
    let head: &[&str] = match what { "testate" => &MASTHEADS, "fascicoli" => &ISSUES, "articoli" => &ARTICLES, _ => return Err(bad("Valore non valido.", "cosa")) };
    if body.len() > LARGE { return Err(Error::new(413, "Il file è troppo grande.")); }
    let src = exchange::decode(body);
    let sep = exchange::delimiter(&src).unwrap_or(b',');
    let mut rd = csv::ReaderBuilder::new().delimiter(sep).flexible(true).from_reader(src.as_bytes());
    let mut strange = vec![];
    let cols: Vec<Option<&str>> = rd.headers().map_err(|_| Error::new(422, "Il file non è un CSV leggibile."))?.iter().map(|h| {
        let k = text::trim(exchange::unescape_formula(h)).to_lowercase().replace(' ', "_");
        let known = head.iter().find(|x| **x == k).or_else(|| ALIASES.iter().find(|(n, a)| a.contains(&k.as_str()) && head.contains(n)).map(|(n, _)| n)).copied();
        if known.is_none() && !k.is_empty() { strange.push(h.to_string()); }
        known
    }).collect();
    let key = if what == "fascicoli" { "testata" } else { "titolo" };
    if !(cols.contains(&Some(key)) || what == "fascicoli" && cols.contains(&Some("issn"))) { return Err(Error::new(422, "Nel file manca la colonna del titolo.")); }
    let tx = c.unchecked_transaction()?;
    let (mut new, mut upd, mut skip, mut errors, mut seen, mut later) = (0, 0, 0, vec![], vec![], vec![]);
    for (n, rec) in rd.records().enumerate() {
        if n >= ROWS { return Err(Error::new(413, "Il file ha troppe righe.")); }
        let line = n + 2;
        let Ok(rec) = rec else { errors.push(json!({ "riga": line, "titolo": "", "errore": "Riga illeggibile." })); continue };
        let mut b = Map::new();
        for (k, v) in cols.iter().zip(rec.iter()) { let v = text::trim(exchange::unescape_formula(v)); if let Some(k) = k { if !v.is_empty() && !b.contains_key(*k) { b.insert(k.to_string(), json!(v)); } } }
        if b.is_empty() { continue; }
        let title = [b.get(key), b.get("numero").filter(|_| what == "fascicoli"), b.get("anno").filter(|_| what == "fascicoli")].into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" · ");
        c.execute_batch("SAVEPOINT riga")?;
        let done = match what { "testate" => one_masthead(c, b, &mut later), "fascicoli" => one_issue(c, b), _ => one_article(c, b) };
        let how = match &done { Ok('n') => { new += 1; "nuovo" } Ok('a') => { upd += 1; "aggiornato" } Ok(_) => { skip += 1; "presente" } Err(_) => "errore" };
        if let Err(e) = done {
            c.execute_batch("ROLLBACK TO riga")?;
            errors.push(json!({ "riga": line, "titolo": title, "errore": e.msg, "campo": e.data["field"] }));
        }
        c.execute_batch("RELEASE riga")?;
        if seen.len() < 12 { seen.push(json!({ "riga": line, "titolo": title, "esito": how })); }
    }
    // a masthead may come before the one it goes on from: they are tied when all are in
    for (id, col, name) in later { if let Some(up) = masthead(c, "", &name)?.filter(|u| *u != id) { let _ = em::save_masthead(c, Some(id), &json!({ col: up })); } }
    if run { tx.commit()? } else { tx.rollback()? }
    let wrong = errors.len();
    errors.truncate(200);
    Ok(json!({ "nuovi": new, "aggiornati": upd, "saltati": skip, "errori": errors, "sbagliate": wrong, "colonne_ignote": strange, "anteprima": seen }))
}

fn take(b: &mut Map<String, Value>, k: &str) -> String { b.remove(k).and_then(|v| v.as_str().map(String::from)).unwrap_or_default() }
/// "Mensile" is "mensile", "in restauro" is "in_restauro".
fn low(b: &mut Map<String, Value>, l: &[&str]) { for k in l { if let Some(v) = b.get_mut(*k) { *v = json!(v.as_str().unwrap_or("").to_lowercase().replace(' ', "_")); } } }

fn one_masthead(c: &Connection, mut b: Map<String, Value>, later: &mut Vec<(i64, &'static str, String)>) -> Res<char> {
    let (title, genre) = (b.get("titolo").and_then(|v| v.as_str()).unwrap_or("").to_string(), take(&mut b, "genere"));
    let old = masthead(c, b.get("issn").or(b.get("e_issn")).and_then(|v| v.as_str()).unwrap_or(""), &title)?;
    let up = [("precedente_id", take(&mut b, "continua")), ("supplemento_di", take(&mut b, "supplemento_a"))];
    if let Some(e) = b.get_mut("editori") { *e = json!(names::split(e.as_str().unwrap_or("")).into_iter().map(|n| json!({ "nome": n })).collect::<Vec<_>>()); }
    if !genre.is_empty() { b.insert("genere_id".into(), json!(exchange::genre(c, &genre)?)); }
    low(&mut b, &["tipo", "periodicita", "stato"]);
    let id = em::save_masthead(c, old, &Value::Object(b))?;
    later.extend(up.into_iter().filter(|x| !x.1.is_empty()).map(|(k, n)| (id, k, n)));
    Ok(if old.is_some() { 'a' } else { 'n' })
}

fn one_issue(c: &Connection, mut b: Map<String, Value>) -> Res<char> {
    let (title, issn) = (take(&mut b, "testata"), take(&mut b, "issn"));
    let t = match masthead(c, &issn, &title)? { Some(i) => i, None => em::save_masthead(c, None, &json!({ "titolo": title, "issn": issn }))? };
    let y = em::year(c, t, &json!(take(&mut b, "anno")), &take(&mut b, "volume"))?;
    let (series, bound, place) = (take(&mut b, "serie"), take(&mut b, "rilegata"), take(&mut b, "posizione"));
    if !series.is_empty() { c.execute("UPDATE emeroteca_annate SET serie = coalesce(serie, ?) WHERE id = ?", rusqlite::params![series.chars().take(100).collect::<String>(), y])?; }
    if exchange::yes(&bound) { c.execute("UPDATE emeroteca_annate SET rilegata = 1 WHERE id = ?", [y])?; }
    // a place nobody made is not made here: its kind is not known
    if let Some(p) = rows(c, "SELECT id FROM posizioni WHERE piega(percorso) = ?", &[Sql::Text(text::fold(&place))])?.pop() { b.insert("posizione_id".into(), p["id"].clone()); }
    if let Some(d) = b.get("data_pubblicazione").and_then(|v| v.as_str()).and_then(exchange::date) { b.insert("data_pubblicazione".into(), json!(d)); }
    low(&mut b, &["tipo", "stato", "condizione", "acquisizione"]);
    let text = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    // an issue without a number is known by its title or its day
    let old = rows(c, "SELECT id FROM emeroteca_fascicoli WHERE annata_id = ?1 AND numero = ?2 AND (?2 <> '' OR coalesce(titolo, '') = ?3 AND coalesce(data_pubblicazione, '') = ?4 AND coalesce(data_copertina, '') = ?5) LIMIT 1",
        &[int(y), Sql::Text(text("numero")), Sql::Text(text("titolo")), Sql::Text(text("data_pubblicazione")), Sql::Text(text("data_copertina"))])?.pop().and_then(|x| x["id"].as_i64());
    b.insert("annata_id".into(), json!(y));
    em::save_issue(c, old, &Value::Object(b))?;
    Ok(if old.is_some() { 'a' } else { 'n' })
}

fn one_article(c: &Connection, mut b: Map<String, Value>) -> Res<char> {
    let (place, issn) = (take(&mut b, "testata"), take(&mut b, "issn"));
    let text = |b: &Map<String, Value>, k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let at = if place.is_empty() && issn.is_empty() { None } else { masthead(c, &issn, &place)? };
    match at {
        Some(t) => {
            b.insert("testata_id".into(), json!(t));
            let f = rows(c, "SELECT f.id FROM emeroteca_fascicoli f JOIN emeroteca_annate a ON a.id = f.annata_id WHERE a.testata_id = ?1 AND CAST(a.anno AS TEXT) = ?2 AND f.numero = ?3 AND f.numero <> '' AND (?4 = '' OR a.volume = ?4 OR a.volume = '')", &[int(t), Sql::Text(text(&b, "anno")), Sql::Text(text(&b, "numero")), Sql::Text(text(&b, "volume"))])?;
            if let [f] = &f[..] { b.insert("fascicolo_id".into(), f["id"].clone()); }
        }
        None => {
            if !place.is_empty() { b.insert("contenitore".into(), json!(place)); }
            if !issn.is_empty() { b.insert("issn".into(), json!(issn)); }
        }
    }
    low(&mut b, &["tipo"]);
    if let Some(a) = b.get_mut("autori") { *a = json!(names::split(a.as_str().unwrap_or("")).into_iter().map(|n| json!({ "nome": n })).collect::<Vec<_>>()); }
    let new = em::save_article(c, None, &Value::Object(b))?;
    // the same article twice: the same DOI, or the same title in the same place and year
    let twin = rows(c, "SELECT o.id FROM emeroteca_articoli o JOIN emeroteca_articoli n ON n.id = ?1 LEFT JOIN emeroteca_fascicoli f ON f.id = o.fascicolo_id LEFT JOIN emeroteca_annate a ON a.id = f.annata_id LEFT JOIN emeroteca_fascicoli g ON g.id = n.fascicolo_id LEFT JOIN emeroteca_annate h ON h.id = g.annata_id \
        WHERE o.id <> n.id AND (o.doi = n.doi OR piega(o.titolo) = piega(n.titolo) AND o.testata_id IS n.testata_id AND piega(coalesce(o.contenitore, '')) = piega(coalesce(n.contenitore, '')) AND coalesce(a.anno, o.anno) IS coalesce(h.anno, n.anno) AND coalesce(f.numero, o.numero) IS coalesce(g.numero, n.numero)) LIMIT 1", &[int(new)])?;
    if twin.is_empty() { return Ok('n'); }
    c.execute_batch("ROLLBACK TO riga")?;
    Ok('g')
}
