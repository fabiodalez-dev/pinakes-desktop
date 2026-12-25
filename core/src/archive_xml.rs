//! Archival descriptions in and out: MARC21 and danMARC2 as Pinakes on the web writes and reads them
//! (ArchivesPlugin), EAD3, Dublin Core, METS and RiC-O.
use crate::{archives, db, exchange, lang, text, Error, Res};
use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, params_from_iter, types::ValueRef, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const MAX_BYTES: usize = 50 * 1024 * 1024;
const MAX_RECORDS: usize = 100_000;
/// How far up a tree is followed: real ones have a handful of levels.
const MAX_DEPTH: usize = 1000;
const MAX_STEPS: usize = 20_000_000;
const MARC_NS: &str = "http://www.loc.gov/MARC21/slim";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Level, danMARC2 008 *c, MARC21 351 $c.
const LEVELS: [(&str, &str, &str); 4] = [("fonds", "a", "Fonds"), ("series", "b", "Series"), ("file", "c", "File"), ("item", "d", "Item")];
/// Material, danMARC2 009 *a and *g, MARC21 leader/06 of an item, 655 $a. The web knows the danMARC2 codes of the
/// first eight only: for the others it falls back to "text", and 245 *m says which one it was.
const MATERIALS: [(&str, &str, &str, char, &str); 15] = [
    ("text", "b", "bf", 't', "Textual records"), ("photograph", "g", "hf", 'k', "Photographs"), ("poster", "g", "hp", 'k', "Posters"),
    ("postcard", "g", "hm", 'k', "Postcards"), ("drawing", "g", "hd", 'k', "Drawings"), ("audio", "l", "lm", 'i', "Sound recordings"),
    ("video", "v", "vm", 'g', "Video recordings"), ("other", "x", "xx", 'p', "Other materials"), ("map", "g", "hk", 'f', "Maps"),
    ("picture", "g", "hb", 'k', "Pictures"), ("object", "x", "ho", 'r', "Objects"), ("film", "l", "lf", 'g', "Motion pictures"),
    ("microform", "b", "bm", 't', "Microforms"), ("electronic", "l", "le", 'm', "Electronic records"), ("mixed", "x", "zz", 'p', "Mixed materials"),
];
const COLORS: [(&str, &str); 3] = [("bw", "black-and-white"), ("color", "colour"), ("mixed", "mixed")];
/// Role, MARC relator code, RiC-O predicate from the agent to the unit.
const ROLES: [(&str, &str, &str); 5] = [
    ("creator", "cre", "ric:isCreatorOf"), ("subject", "", "ric:isSubjectOf"), ("recipient", "rcp", "ric:isAddresseeOf"),
    ("custodian", "own", "ric:isOrWasCustodianOf"), ("associated", "asn", "ric:isAssociatedWith"),
];
const STATUSES: [&str; 3] = ["unclassified", "cataloguing", "completed"];
const ACCRUALS: [&str; 4] = ["none", "completed", "ongoing", "irregular"];
const GENDERS: [&str; 4] = ["female", "male", "other", "unknown"];
/// One column, one field $a of the authority record.
const AGENT_NOTES: [(&str, &str); 5] = [("024", "identifiers"), ("368", "legal_status"), ("372", "functions"), ("377", "mandates"), ("373", "internal_structure")];

// ---- what is in the library ------------------------------------------------

/// A row by column name, without what is empty; the values are fit for XML already.
type Row = HashMap<String, String>;

fn g<'a>(r: &'a Row, k: &str) -> &'a str {
    r.get(k).map_or("", |s| s.as_str())
}
fn num(r: &Row, k: &str) -> i64 {
    g(r, k).parse().unwrap_or(0)
}
/// Trimmed and without the characters XML 1.0 has no way to write.
fn clean(s: &str) -> String {
    let s: String = s.chars().filter(|c| matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{fffd}' | '\u{10000}'..)).collect();
    text::trim(&s).into()
}

fn rows(c: &Connection, sql: &str) -> Res<Vec<Row>> {
    let mut st = c.prepare(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|n| n.to_string()).collect();
    let all = st.query_map([], |r| {
        let mut row = Row::new();
        for (i, n) in names.iter().enumerate().filter(|(_, n)| !n.starts_with("cerca")) {
            let v = match r.get_ref(i)? {
                ValueRef::Integer(x) => x.to_string(),
                ValueRef::Real(x) => x.to_string(),
                ValueRef::Text(t) => clean(&String::from_utf8_lossy(t)),
                _ => continue,
            };
            if !v.is_empty() { row.insert(n.clone(), v); }
        }
        Ok(row)
    })?.collect::<Result<_, _>>()?;
    Ok(all)
}

struct Archive {
    /// In the order of the tree, with the depth under the topmost unit that goes out.
    units: Vec<(usize, Row)>,
    /// Title, "(institution)code" and urn of every unit of the library.
    refs: HashMap<i64, (String, String, String)>,
    agents: Vec<Row>,
    /// Unit to positions in `agents`, in alphabetical order.
    roles: HashMap<i64, Vec<(usize, String)>>,
    files: HashMap<i64, Vec<Row>>,
    acts: Vec<Row>,
    places: Vec<Row>,
    rels: Vec<Row>,
    /// Unit to the titles of its activities and to the names of its places.
    topics: HashMap<i64, Vec<String>>,
    spots: HashMap<i64, Vec<String>>,
}

fn inst(u: &Row) -> &str {
    match g(u, "institution_code") { "" => "PINAKES", s => s }
}
fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The units in the order of the tree. Neither depth nor a circle in the parents can stop it.
fn tree(mut all: Vec<Row>, ids: &HashSet<i64>) -> Vec<(usize, Row)> {
    all.sort_by_cached_key(|u| (num(u, "ordine"), g(u, "reference_code").to_lowercase(), num(u, "id")));
    let known: HashSet<i64> = all.iter().map(|u| num(u, "id")).collect();
    let mut kids: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, u) in all.iter().enumerate() {
        let p = num(u, "parent_id");
        kids.entry(if known.contains(&p) { p } else { 0 }).or_default().push(i);
    }
    let (mut seen, mut order) = (vec![false; all.len()], vec![]);
    let roots = kids.get(&0).cloned().unwrap_or_default();
    for start in roots.into_iter().chain(0..all.len()) {
        let mut stack = vec![(start, None::<usize>)];
        while let Some((i, above)) = stack.pop() {
            if std::mem::replace(&mut seen[i], true) { continue; }
            let id = num(&all[i], "id");
            let depth = above.map(|d| d + 1).or((ids.is_empty() || ids.contains(&id)).then_some(0));
            if let Some(d) = depth { order.push((d, i)); }
            stack.extend(kids.get(&id).into_iter().flatten().rev().map(|k| (*k, depth)));
        }
    }
    order.into_iter().map(|(d, i)| (d, std::mem::take(&mut all[i]))).collect()
}

/// Adds whoever stands above the ones already wanted.
fn with_parents(want: &mut HashSet<(String, i64)>, kind: &str, all: &[Row]) {
    let up: HashMap<i64, i64> = all.iter().map(|r| (num(r, "id"), num(r, "parent_id"))).collect();
    let mut todo: Vec<i64> = want.iter().filter(|w| w.0 == kind).map(|w| w.1).collect();
    while let Some(p) = todo.pop().and_then(|i| up.get(&i).copied()) {
        if p != 0 && want.insert((kind.into(), p)) { todo.push(p); }
    }
}

/// Unit to the names of what it is related with, whichever way the relation was written.
fn related(rels: &[Row], kind: &str, all: &[Row], name: &str) -> HashMap<i64, Vec<String>> {
    let by: HashMap<i64, &str> = all.iter().map(|a| (num(a, "id"), g(a, name))).collect();
    let mut out: HashMap<i64, Vec<String>> = HashMap::new();
    for r in rels {
        let (u, x) = match (g(r, "da_tipo"), g(r, "a_tipo")) {
            ("unita", k) if k == kind => (num(r, "da_id"), num(r, "a_id")),
            (k, "unita") if k == kind => (num(r, "a_id"), num(r, "da_id")),
            _ => continue,
        };
        if let Some(n) = by.get(&x) { out.entry(u).or_default().push(n.to_string()); }
    }
    out.values_mut().for_each(|v| { v.sort(); v.dedup() });
    out
}

fn load(c: &Connection, ids: &[i64]) -> Res<Archive> {
    let all = rows(c, "SELECT * FROM archivio_unita")?;
    let refs = all.iter().map(|u| {
        let code = g(u, "reference_code");
        (num(u, "id"), (g(u, "constructed_title").to_string(), format!("({}){code}", inst(u)), format!("urn:pinakes:{}:{}", percent(inst(u)), percent(code))))
    }).collect();
    let units = tree(all, &ids.iter().copied().collect());
    if units.is_empty() && !ids.is_empty() { return Err(rusqlite::Error::QueryReturnedNoRows.into()); }
    let mut agents = rows(c, "SELECT * FROM archivio_soggetti")?;
    let (mut acts, mut places) = (rows(c, "SELECT * FROM archivio_attivita ORDER BY title, id")?, rows(c, "SELECT * FROM archivio_luoghi ORDER BY name, id")?);
    let mut rels = rows(c, "SELECT * FROM archivio_relazioni ORDER BY id")?;
    let links = rows(c, "SELECT * FROM archivio_ruoli ORDER BY unita_id, role")?;
    if !ids.is_empty() {
        let end = |r: &Row, s: &str| (g(r, &format!("{s}_tipo")).to_string(), num(r, &format!("{s}_id")));
        let ours: HashSet<(String, i64)> = units.iter().map(|(_, u)| ("unita".into(), num(u, "id"))).collect();
        let mut want = ours.clone();
        want.extend(links.iter().filter(|l| ours.contains(&("unita".into(), num(l, "unita_id")))).map(|l| ("soggetti".into(), num(l, "soggetto_id"))));
        want.extend(rels.iter().map(|r| [end(r, "da"), end(r, "a")]).filter(|e| e.iter().any(|x| ours.contains(x))).flatten().filter(|e| e.0 != "unita"));
        with_parents(&mut want, "attivita", &acts);
        with_parents(&mut want, "luoghi", &places);
        acts.retain(|a| want.contains(&("attivita".into(), num(a, "id"))));
        want.extend(acts.iter().map(|a| ("soggetti".into(), num(a, "agent_id"))));
        agents.retain(|a| want.contains(&("soggetti".into(), num(a, "id"))));
        places.retain(|a| want.contains(&("luoghi".into(), num(a, "id"))));
        rels.retain(|r| {
            let e = [end(r, "da"), end(r, "a")];
            e.iter().any(|x| ours.contains(x)) || e.iter().all(|x| want.contains(x))
        });
    }
    agents.sort_by_cached_key(|a| (g(a, "authorised_form").to_string(), g(a, "type").to_string(), g(a, "dates_of_existence").to_string(), num(a, "id")));
    let at: HashMap<i64, usize> = agents.iter().enumerate().map(|(i, a)| (num(a, "id"), i)).collect();
    let mut roles: HashMap<i64, Vec<(usize, String)>> = HashMap::new();
    for l in &links {
        if let Some(i) = at.get(&num(l, "soggetto_id")) { roles.entry(num(l, "unita_id")).or_default().push((*i, g(l, "role").into())); }
    }
    roles.values_mut().for_each(|v| v.sort());
    let mut files: HashMap<i64, Vec<Row>> = HashMap::new();
    for f in rows(c, "SELECT * FROM archivio_file ORDER BY ordine, id")? { files.entry(num(&f, "unita_id")).or_default().push(f); }
    let (topics, spots) = (related(&rels, "attivita", &acts, "title"), related(&rels, "luoghi", &places, "name"));
    Ok(Archive { units, refs, agents, roles, files, acts, places, rels, topics, spots })
}

impl Archive {
    fn names<'a>(&'a self, u: &Row) -> impl Iterator<Item = (&'a Row, usize, &'a str)> {
        self.roles.get(&num(u, "id")).into_iter().flatten().map(|(i, r)| (&self.agents[*i], *i, r.as_str()))
    }
    fn files(&self, u: &Row) -> impl Iterator<Item = &Row> {
        self.files.get(&num(u, "id")).into_iter().flatten()
    }
    fn urn(&self, id: i64) -> &str {
        self.refs.get(&id).map_or("", |r| &r.2)
    }
    fn topics(&self, u: &Row) -> &[String] {
        self.topics.get(&num(u, "id")).map_or(&[], |v| v)
    }
    fn spots(&self, u: &Row) -> &[String] {
        self.spots.get(&num(u, "id")).map_or(&[], |v| v)
    }
}

// ---- writing XML -----------------------------------------------------------

struct Xml { out: String, open: Vec<&'static str> }

impl Xml {
    fn new() -> Self {
        Xml { out: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".into(), open: vec![] }
    }
    fn esc(&mut self, s: &str, attr: bool) {
        for c in s.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                '\r' => self.out.push_str("&#13;"),
                '"' if attr => self.out.push_str("&quot;"),
                '\n' if attr => self.out.push_str("&#10;"),
                '\t' if attr => self.out.push_str("&#9;"),
                c => self.out.push(c),
            }
        }
    }
    fn line(&mut self) {
        self.out.push('\n');
        // past this the blanks would weigh more than the descriptions
        for _ in 0..self.open.len().min(20) { self.out.push(' '); }
    }
    fn start(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.line();
        self.out.push('<');
        self.out.push_str(tag);
        for (k, v) in attrs {
            self.out.push_str(&format!(" {k}=\""));
            self.esc(v, true);
            self.out.push('"');
        }
    }
    fn open(&mut self, tag: &'static str, attrs: &[(&str, &str)]) {
        self.start(tag, attrs);
        self.out.push('>');
        self.open.push(tag);
    }
    fn close(&mut self) {
        if let Some(t) = self.open.pop() {
            self.line();
            self.out.push_str(&format!("</{t}>"));
        }
    }
    fn leaf(&mut self, tag: &str, attrs: &[(&str, &str)], body: &str) {
        self.start(tag, attrs);
        if body.is_empty() { self.out.push_str("/>"); return; }
        self.out.push('>');
        self.esc(body, false);
        self.out.push_str(&format!("</{tag}>"));
    }
    /// Only when there is something to say.
    fn some(&mut self, tag: &str, attrs: &[(&str, &str)], body: &str) {
        if !body.is_empty() { self.leaf(tag, attrs, body); }
    }
    fn control(&mut self, tag: &str, v: &str) {
        self.some("controlfield", &[("tag", tag)], v);
    }
    /// `ind`: the two indicators. Empty subfields are left out, and so is a field without any.
    fn field(&mut self, tag: &str, ind: &str, subs: &[(&str, &str)]) {
        if subs.iter().all(|s| s.1.is_empty()) { return; }
        let (a, b) = ind.split_at(1);
        self.open("datafield", &[("tag", tag), ("ind1", a), ("ind2", b)]);
        for (code, v) in subs { self.some("subfield", &[("code", code)], v); }
        self.close();
    }
    fn end(mut self) -> Vec<u8> {
        while !self.open.is_empty() { self.close(); }
        self.out.push('\n');
        self.out.into_bytes()
    }
}

// ---- dates -----------------------------------------------------------------

fn moment(s: &str) -> Option<NaiveDateTime> {
    let day = || NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0);
    ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.fZ"].iter().find_map(|f| NaiveDateTime::parse_from_str(s, f).ok()).or_else(day)
}
fn stamp(s: &str, f: &str) -> String {
    moment(s).map(|d| d.format(f).to_string()).unwrap_or_default()
}
fn iso(s: &str) -> String {
    stamp(s, "%Y-%m-%dT%H:%M:%SZ")
}
/// The range the web's column holds.
fn year(s: &str) -> Option<i64> {
    s.trim().parse::<i16>().ok().map(i64::from)
}
/// "1900-1950", or the only year there is.
fn span(u: &Row, sep: &str) -> String {
    match (g(u, "date_start"), g(u, "date_end")) {
        ("", e) => e.into(),
        (s, e) if e.is_empty() || e == s => s.into(),
        (s, e) => format!("{s}{sep}{e}"),
    }
}
fn languages(u: &Row) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in re!(r"[,;\s]+").split(&g(u, "language_codes").to_lowercase()).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == l) { out.push(l.into()); }
    }
    out
}

// ---- MARC, out -------------------------------------------------------------

/// "(PINAKES)authority_3": the third authority record of the same file, whatever its number in the library.
fn authority(i: usize) -> String {
    format!("authority_{}", i + 1)
}

fn danmarc_unit(x: &mut Xml, a: &Archive, u: &Row) {
    let v = |k| g(u, k);
    x.open("record", &[("type", "Bibliographic")]);
    let mut put = |tag: &str, subs: &[(&str, &str)]| x.field(tag, "  ", subs);
    let m = MATERIALS.iter().find(|m| m.0 == v("specific_material")).unwrap_or(&MATERIALS[0]);
    let registered = stamp(v("registration_date"), "%Y-%m-%d");
    put("009", &[("a", m.1), ("g", m.2)]);
    put("001", &[("a", v("reference_code")), ("b", inst(u)), ("d", &registered)]);
    put("008", &[("a", v("date_start")), ("z", v("date_end")), ("c", LEVELS.iter().find(|l| l.0 == v("level")).map_or("", |l| l.1)), ("l", v("language_codes"))]);
    // danMARC2's own field for the record above; the web writes no hierarchy here and skips it on the way in
    if let Some((_, r, _)) = a.refs.get(&num(u, "parent_id")) { put("014", &[("a", r)]); }
    put("088", &[("a", v("local_classification"))]);
    put("096", &[("a", v("local_classification")), ("c", v("collection_name"))]);
    put("241", &[("a", v("formal_title"))]);
    let kind = if m.0 == "text" { String::new() } else { format!("[{}]", m.0) };
    put("245", &[("a", v("constructed_title")), ("e", v("photographer")), ("f", v("publisher")), ("m", &kind)]);
    put("260", &[("c", &span(u, "-"))]);
    put("300", &[("a", v("extent")), ("b", COLORS.iter().find(|c| c.0 == v("color_mode")).map_or("", |c| c.1)), ("c", v("dimensions"))]);
    put("501", &[("a", v("predominant_dates")), ("b", v("date_gaps"))]);
    put("504", &[("a", v("scope_content"))]);
    put("512", &[("a", &registered), ("b", v("material_status")), ("c", v("arrangement_system"))]);
    put("513", &[("a", v("access_conditions"))]);
    put("518", &[("a", v("access_conditions")), ("b", v("reproduction_rules"))]);
    put("520", &[("a", v("archival_history")), ("b", v("acquisition_source"))]);
    put("525", &[("a", v("related_units"))]);
    put("526", &[("a", v("finding_aids"))]);
    put("529", &[("a", v("originals_location")), ("b", v("copies_location"))]);
    put("852", &[("c", v("physical_location"))]);
    for (p, i, role) in a.names(u) {
        let block = match role { "creator" => "1", "subject" => "6", _ => "7" };
        let (tag, ind) = match g(p, "type") { "corporate" => ("10", "  "), "family" => ("00", "3 "), _ => ("00", "  ") };
        x.field(&format!("{block}{tag}"), ind, &[("a", g(p, "authorised_form")), ("d", g(p, "dates_of_existence")), ("e", role), ("0", &format!("(PINAKES){}", authority(i)))]);
    }
    x.close();
}

/// A name as 1XX (creator), 6XX (subject) or 7XX (the others, and creators after the first).
fn marc21_name(x: &mut Xml, block: char, p: &Row, i: usize, role: &str) {
    let corporate = g(p, "type") == "corporate";
    let ind = format!("{}{}", if corporate { '2' } else if g(p, "type") == "family" { '3' } else { '1' }, if block == '6' { '4' } else { ' ' });
    // the $d of X10 is the date of a meeting
    let dates = if corporate { "" } else { g(p, "dates_of_existence") };
    let (e, code) = if block == '6' { ("", "") } else { (role, ROLES.iter().find(|r| r.0 == role).map_or("", |r| r.1)) };
    x.field(&format!("{block}{}", if corporate { "10" } else { "00" }), &ind, &[("a", g(p, "authorised_form")), ("d", dates), ("e", e), ("4", code), ("0", &format!("(PINAKES){}", authority(i)))]);
}

/// How the web cites a unit in 524: a record that has it comes from Pinakes, and its title is taken to the letter.
fn citation(title: &str, code: &str, inst: &str) -> String {
    [title, code, inst].iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

fn marc21_unit(x: &mut Xml, a: &Archive, u: &Row) {
    let v = |k| g(u, k);
    let item = v("level") == "item";
    let m = MATERIALS.iter().find(|m| m.0 == v("specific_material")).unwrap_or(&MATERIALS[0]);
    x.open("record", &[]);
    x.leaf("leader", &[], &format!("00000n{}{}aa2200000 i 4500", if item { m.3 } else { 'p' }, if item { 'd' } else { 'c' }));
    x.control("001", v("reference_code"));
    x.control("003", inst(u));
    let latest = stamp(v("updated_at"), "%Y%m%d%H%M%S");
    if !latest.is_empty() { x.control("005", &format!("{latest}.0")); }
    let entered = ["registration_date", "created_at"].iter().map(|k| stamp(v(k), "%y%m%d")).find(|s| !s.is_empty()).unwrap_or_else(|| chrono::Utc::now().format("%y%m%d").to_string());
    let y = |k| v(k).parse::<i64>().ok().filter(|y| (1..=9999).contains(y));
    let (kind, d1, d2) = match (y("date_start"), y("date_end")) {
        (Some(s), Some(e)) if s != e => ('i', format!("{s:04}"), format!("{e:04}")),
        (Some(s), _) => ('s', format!("{s:04}"), "    ".into()),
        (None, Some(e)) if v("date_start").is_empty() => ('i', "uuuu".into(), format!("{e:04}")),
        _ => ('n', "uuuu".into(), "uuuu".into()),
    };
    let (codes, short): (Vec<String>, Vec<String>) = languages(u).into_iter().filter(|l| l.bytes().all(|b| b.is_ascii_lowercase()) && [2, 3].contains(&l.len())).partition(|l| l.len() == 3);
    x.control("008", &format!("{entered}{kind}{d1}{d2}xx {:17}{}  ", "", codes.first().map_or("und", |l| l)));
    x.field("024", "8 ", &[("a", v("ark_identifier"))]);
    x.field("040", "  ", &[("a", inst(u)), ("c", inst(u))]);
    x.field("041", "0 ", &codes.iter().map(|l| ("a", l.as_str())).collect::<Vec<_>>());
    if !short.is_empty() { x.field("041", "07", &short.iter().map(|l| ("a", l.as_str())).chain([("2", "iso639-1")]).collect::<Vec<_>>()); }
    x.field("090", "  ", &[("a", v("local_classification"))]);
    let names: Vec<_> = a.names(u).collect();
    let main = names.iter().find(|n| n.2 == "creator");
    if let Some((p, i, r)) = main { marc21_name(x, '1', p, *i, r); }
    let dates = if v("date_start").is_empty() { String::new() } else { span(u, "-") };
    x.field("245", if main.is_some() { "10" } else { "00" }, &[("a", v("constructed_title")), ("f", &dates), ("g", v("predominant_dates"))]);
    x.field("246", "1 ", &[("a", v("formal_title"))]);
    x.field("264", " 1", &[("b", v("publisher"))]);
    x.field("300", "  ", &[("a", v("extent")), ("b", COLORS.iter().find(|c| c.0 == v("color_mode")).map_or("", |c| c.1)), ("c", v("dimensions"))]);
    x.field("351", "  ", &[("b", v("arrangement_system")), ("c", LEVELS.iter().find(|l| l.0 == v("level")).map_or("", |l| l.2))]);
    x.field("500", "  ", &[("a", v("date_gaps"))]);
    x.field("506", "  ", &[("a", v("access_conditions"))]);
    x.field("520", "2 ", &[("a", v("scope_content"))]);
    x.field("524", "  ", &[("a", &citation(v("constructed_title"), v("reference_code"), inst(u)))]);
    x.field("530", "  ", &[("a", v("copies_location"))]);
    x.field("535", "1 ", &[("a", v("originals_location"))]);
    x.field("540", "  ", &[("a", v("reproduction_rules")), ("u", v("rights_statement_url"))]);
    x.field("541", "  ", &[("a", v("acquisition_source"))]);
    x.field("544", "  ", &[("n", v("related_units"))]);
    if let Some((p, ..)) = main { x.field("545", if g(p, "type") == "corporate" { "1 " } else { "0 " }, &[("a", g(p, "history"))]); }
    let spoken: Vec<String> = codes.iter().map(|l| {
        let n = lang::normalize(l);
        if n == text::title_case(l) { l.clone() } else { lang::english(&n) }
    }).collect();
    x.field("546", "  ", &[("a", &spoken.join("; "))]);
    x.field("555", "0 ", &[("a", v("finding_aids"))]);
    x.field("561", "  ", &[("a", v("archival_history"))]);
    x.field("562", "  ", &[("c", v("version_note"))]);
    let registered = stamp(v("registration_date"), "%Y-%m-%d");
    if !registered.is_empty() || !["", "unclassified"].contains(&v("material_status")) {
        x.field("583", "  ", &[("a", "processed"), ("c", &registered), ("l", v("material_status"))]);
    }
    if !v("appraisal").is_empty() { x.field("583", "  ", &[("a", "appraised"), ("z", v("appraisal"))]); }
    // a private note, so that what was kept from the public is not published by whoever reads the file
    if v("published") == "0" { x.field("583", "0 ", &[("a", "unpublished")]); }
    x.field("584", "  ", &[("a", v("accruals"))]);
    for (p, i, r) in names.iter().filter(|n| n.2 == "subject") { marc21_name(x, '6', p, *i, r); }
    for t in a.topics(u) { x.field("650", " 4", &[("a", t)]); }
    for t in a.spots(u) { x.field("651", " 4", &[("a", t)]); }
    x.field("655", " 4", &[("a", m.4)]);
    for (p, i, r) in names.iter().filter(|n| n.2 == "creator").skip(1).chain(names.iter().filter(|n| !["creator", "subject"].contains(&n.2))) { marc21_name(x, '7', p, *i, r); }
    if !v("photographer").is_empty() { x.field("700", "1 ", &[("a", v("photographer")), ("e", "photographer"), ("4", "pht")]); }
    if let Some((t, r, _)) = a.refs.get(&num(u, "parent_id")) { x.field("773", "0 ", &[("t", t), ("w", r)]); }
    if !v("collection_name").is_empty() || !v("physical_location").is_empty() {
        x.field("852", "  ", &[("a", inst(u)), ("b", v("collection_name")), ("c", v("physical_location"))]);
    }
    if !v("iiif_manifest_url").is_empty() { x.field("856", "4 ", &[("u", v("iiif_manifest_url")), ("q", "application/ld+json"), ("y", "IIIF Manifest")]); }
    for f in a.files(u) { x.field("856", "4 ", &[("u", &percent(g(f, "file"))), ("q", g(f, "mime")), ("y", file_name(f))]); }
    x.close();
}
fn file_name(f: &Row) -> &str {
    match g(f, "nome") { "" => g(f, "file"), n => n }
}

/// The authority record of the web, with more in it. The web takes every 100 for a person: a family goes
/// without `type`, and the web passes over it. The leader is there for the schema of MARC21.
fn marc_agent(x: &mut Xml, p: &Row, i: usize) {
    let v = |k| g(p, k);
    let family = v("type") == "family";
    x.open("record", if family { &[] } else { &[("type", "Authority")] });
    x.leaf("leader", &[], "00000nz  a2200000n  4500");
    x.control("001", &authority(i));
    x.control("003", "PINAKES");
    x.field("046", "  ", &[("f", v("birth_date")), ("g", v("death_date"))]);
    x.field(if v("type") == "corporate" { "110" } else { "100" }, if family { "3 " } else { "  " }, &[("a", v("authorised_form")), ("d", v("dates_of_existence"))]);
    for (k, how) in [("parallel_forms", ""), ("other_forms", "other")] {
        for l in v(k).lines().map(text::trim) { if !l.is_empty() { x.field("400", "  ", &[("i", how), ("a", l)]); } }
    }
    for (tag, k) in AGENT_NOTES { x.field(tag, "  ", &[("a", v(k))]); }
    x.field("370", "  ", &[("a", v("places")), ("g", v("place_of_origin"))]);
    x.field("375", "  ", &[("a", v("gender"))]);
    // the web reads history and context from $a alone: $b tells where the second begins
    x.field("678", "  ", &[("a", text::trim(&format!("{}\n{}", v("history"), v("general_context")))), ("b", v("general_context"))]);
    x.field("856", "4 ", &[("u", v("external_refs"))]);
    x.close();
}

fn marc(a: &Archive, dan: bool) -> Vec<u8> {
    let mut x = Xml::new();
    x.open("collection", &[("xmlns", MARC_NS)]);
    for (_, u) in &a.units {
        if dan { danmarc_unit(&mut x, a, u) } else { marc21_unit(&mut x, a, u) }
    }
    for (i, p) in a.agents.iter().enumerate() { marc_agent(&mut x, p, i); }
    x.end()
}

// ---- EAD3 ------------------------------------------------------------------

fn ead_name(x: &mut Xml, p: &Row, role: &str) {
    let (tag, n) = match g(p, "type") { "corporate" => ("corpname", "10"), "family" => ("famname", "00"), _ => ("persname", "00") };
    let block = match role { "creator" => 1, "subject" => 6, _ => 7 };
    x.open(tag, &[("encodinganalog", &format!("{block}{n}")), ("relator", role)]);
    x.leaf("part", &[], g(p, "authorised_form"));
    x.some("part", &[("localtype", "dates")], g(p, "dates_of_existence"));
    x.close();
}

fn ead_day(x: &mut Xml, tag: &str, y: i64) {
    x.leaf(tag, &[("standarddate", &format!("{y:04}"))], &y.to_string());
}

/// What `archdesc` and the components `c` have in common.
fn ead_unit(x: &mut Xml, a: &Archive, u: &Row) {
    let v = |k| g(u, k);
    x.open("did", &[]);
    x.some("unittitle", &[("encodinganalog", "245")], v("constructed_title"));
    x.some("unittitle", &[("altrender", "formal"), ("encodinganalog", "241")], v("formal_title"));
    x.some("unitid", &[("encodinganalog", "001")], v("reference_code"));
    x.some("unitid", &[("localtype", "ark")], v("ark_identifier"));
    x.some("unitid", &[("localtype", "classification")], v("local_classification"));
    x.some("unitdate", &[("unitdatetype", "inclusive")], &span(u, "-"));
    x.some("unitdate", &[("unitdatetype", "bulk")], v("predominant_dates"));
    let (s, e) = (v("date_start").parse::<i64>().ok(), v("date_end").parse::<i64>().ok());
    // a year ISO 8601 can write has its machine form too
    let structured = [s, e].iter().flatten().all(|y| (1..=9999).contains(y));
    if let Some(s) = s.filter(|_| structured) {
        x.open("unitdatestructured", &[("calendar", "gregorian"), ("era", "ce")]);
        match e.filter(|e| *e != s) {
            Some(e) => {
                x.open("daterange", &[]);
                ead_day(x, "fromdate", s);
                ead_day(x, "todate", e);
                x.close();
            }
            None => ead_day(x, "datesingle", s),
        }
        x.close();
    }
    if a.names(u).any(|n| n.2 == "creator") {
        x.open("origination", &[("label", "Creator")]);
        for (p, _, r) in a.names(u).filter(|n| n.2 == "creator") { ead_name(x, p, r); }
        x.close();
    }
    for (k, label) in [("extent", "Extent"), ("dimensions", "Dimensions"), ("color_mode", "Colour")] {
        x.some("physdesc", &[("label", label)], COLORS.iter().find(|c| k == "color_mode" && c.0 == v(k)).map_or(v(k), |c| c.1));
    }
    x.some("physloc", &[], v("physical_location"));
    x.some("didnote", &[("label", "Date gaps")], v("date_gaps"));
    if !v("language_codes").is_empty() {
        x.open("langmaterial", &[]);
        for l in languages(u) { x.leaf("language", &[("langcode", &l)], ""); }
        x.close();
    }
    let mut daos: Vec<[String; 3]> = vec![];
    if !v("iiif_manifest_url").is_empty() { daos.push(["derived".into(), v("iiif_manifest_url").into(), "IIIF Manifest".into()]); }
    daos.extend(a.files(u).map(|f| ["borndigital".into(), percent(g(f, "file")), file_name(f).into()]));
    // a set holds two objects or more
    if daos.len() > 1 { x.open("daoset", &[("coverage", "whole")]); }
    for [t, h, n] in &daos { x.leaf("dao", &[("daotype", t), ("href", h), ("linktitle", n), ("actuate", "onrequest"), ("show", "new")], ""); }
    if daos.len() > 1 { x.close(); }
    x.close();
    let material = MATERIALS.iter().find(|m| m.0 == v("specific_material")).map_or("", |m| m.4);
    let status = [v("material_status"), &stamp(v("registration_date"), "%Y-%m-%d")].iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let notes: [(&'static str, &str, &str); 15] = [
        ("custodhist", "Archival/administrative history", v("archival_history")), ("acqinfo", "Immediate source of acquisition", v("acquisition_source")),
        ("scopecontent", "Scope and content", v("scope_content")), ("appraisal", "Appraisal, destruction and scheduling", v("appraisal")),
        ("accruals", "Accruals", v("accruals")), ("arrangement", "System of arrangement", v("arrangement_system")),
        ("accessrestrict", "Conditions governing access", v("access_conditions")), ("userestrict", "Conditions governing reproduction", v("reproduction_rules")),
        ("userestrict", "Rights statement", v("rights_statement_url")), ("otherfindaid", "Finding aids", v("finding_aids")),
        ("originalsloc", "Existence and location of originals", v("originals_location")), ("altformavail", "Existence and location of copies", v("copies_location")),
        ("relatedmaterial", "Related units of description", v("related_units")), ("processinfo", "Status of the description", &status), ("odd", "Version", v("version_note")),
    ];
    let more = [("odd", "Collection", v("collection_name")), ("odd", "Publisher", v("publisher"))];
    for (tag, head, body) in notes.into_iter().chain(more).filter(|n| !n.2.is_empty()) {
        x.open(tag, &[]);
        x.leaf("head", &[], head);
        x.leaf("p", &[], body);
        x.close();
    }
    x.open("controlaccess", &[]);
    for (p, _, r) in a.names(u).filter(|n| n.2 != "creator") { ead_name(x, p, r); }
    let terms = a.topics(u).iter().map(|t| ("subject", t.as_str())).chain(a.spots(u).iter().map(|t| ("geogname", t.as_str())));
    for (tag, t) in terms.chain([("genreform", material), ("persname", v("photographer"))]).filter(|t| !t.1.is_empty()) {
        x.open(tag, if tag == "persname" { &[("relator", "photographer")] } else { &[] });
        x.leaf("part", &[], t);
        x.close();
    }
    x.close();
}

fn ead3(a: &Archive) -> Vec<u8> {
    let mut x = Xml::new();
    // EAD3 has no wrapper for more finding aids in a file: this is the one the web uses
    let many = a.units.iter().filter(|u| u.0 == 0).count() != 1;
    if many { x.open("eadlist", &[("xmlns:xsi", XSI)]); }
    let base = x.open.len();
    for (n, (depth, u)) in a.units.iter().enumerate() {
        let v = |k| g(u, k);
        let mut attrs = vec![("level", v("level"))];
        if v("published") == "0" { attrs.push(("audience", "internal")); }
        // ead, archdesc and dsc stand over the first level of components
        while x.open.len() > base + if *depth == 0 { 0 } else { depth + 2 } { x.close(); }
        if *depth == 0 {
            x.open("ead", &[("xmlns", "http://ead3.archivists.org/schema/"), ("xmlns:xsi", XSI), ("xsi:schemaLocation", "http://ead3.archivists.org/schema/ https://www.loc.gov/ead/ead3.xsd")]);
            x.open("control", &[("countryencoding", "iso3166-1"), ("dateencoding", "iso8601"), ("langencoding", "iso639-2b")]);
            x.leaf("recordid", &[], if v("ark_identifier").is_empty() { v("reference_code") } else { v("ark_identifier") });
            x.open("filedesc", &[]);
            x.open("titlestmt", &[]);
            x.leaf("titleproper", &[("encodinganalog", "245")], v("constructed_title"));
            x.close();
            x.close();
            x.leaf("maintenancestatus", &[("value", "new")], "");
            x.open("maintenanceagency", &[]);
            x.leaf("agencycode", &[], inst(u));
            x.leaf("agencyname", &[], "Pinakes");
            x.close();
            x.open("maintenancehistory", &[]);
            x.open("maintenanceevent", &[]);
            x.leaf("eventtype", &[("value", "created")], "");
            let made = iso(v("created_at"));
            x.leaf("eventdatetime", &[("standarddatetime", &made)], &made);
            x.leaf("agenttype", &[("value", "machine")], "");
            x.leaf("agent", &[], "Pinakes");
            x.close();
            x.close();
            x.close();
            x.open("archdesc", &attrs);
        } else {
            x.open("c", &attrs);
        }
        ead_unit(&mut x, a, u);
        if *depth == 0 && a.units.get(n + 1).is_some_and(|k| k.0 == 1) { x.open("dsc", &[]); }
    }
    x.end()
}

// ---- Dublin Core and METS --------------------------------------------------

fn dublin(x: &mut Xml, a: &Archive, u: &Row) {
    let v = |k| g(u, k);
    x.open("oai_dc:dc", &[
        ("xmlns:oai_dc", "http://www.openarchives.org/OAI/2.0/oai_dc/"), ("xmlns:dc", "http://purl.org/dc/elements/1.1/"), ("xmlns:xsi", XSI),
        ("xsi:schemaLocation", "http://www.openarchives.org/OAI/2.0/oai_dc/ http://www.openarchives.org/OAI/2.0/oai_dc.xsd"),
    ]);
    let mut put = |k: &str, s: &str| x.some(&format!("dc:{k}"), &[], s);
    put("title", v("constructed_title"));
    put("title", v("formal_title"));
    for (p, _, r) in a.names(u) {
        match r { "creator" => put("creator", g(p, "authorised_form")), "subject" => put("subject", g(p, "authorised_form")), _ => put("contributor", g(p, "authorised_form")) }
    }
    put("contributor", v("photographer"));
    for t in a.topics(u) { put("subject", t); }
    for t in a.spots(u) { put("coverage", t); }
    put("identifier", v("reference_code"));
    put("identifier", a.urn(num(u, "id")));
    put("identifier", v("ark_identifier"));
    put("publisher", inst(u));
    put("date", &span(u, "/"));
    put("description", v("scope_content"));
    if ["fonds", "series"].contains(&v("level")) { put("type", "Collection"); }
    put("type", match v("specific_material") {
        "text" | "microform" => "Text",
        "photograph" | "poster" | "postcard" | "drawing" | "picture" | "map" => "StillImage",
        "audio" => "Sound",
        "video" | "film" => "MovingImage",
        "electronic" | "mixed" => "",
        _ => "PhysicalObject",
    });
    put("format", v("extent"));
    for l in languages(u) { put("language", &l); }
    put("rights", v("access_conditions"));
    put("rights", v("rights_statement_url"));
    put("relation", a.urn(num(u, "parent_id")));
    x.close();
}

fn dc(a: &Archive) -> Vec<u8> {
    let mut x = Xml::new();
    if a.units.len() != 1 { x.open("dclist", &[]); }
    for (_, u) in &a.units {
        dublin(&mut x, a, u);
    }
    x.end()
}

/// One package for all: a description each, and the tree in the structural map.
fn mets(a: &Archive) -> Vec<u8> {
    let mut x = Xml::new();
    let one = a.units.iter().filter(|u| u.0 == 0).count() == 1;
    let (id, label) = match a.units.first() {
        Some((_, u)) if one => (if g(u, "ark_identifier").is_empty() { a.urn(num(u, "id")) } else { g(u, "ark_identifier") }, g(u, "constructed_title")),
        _ => ("urn:pinakes:collection", "Pinakes"),
    };
    x.open("mets:mets", &[
        ("xmlns:mets", "http://www.loc.gov/METS/"), ("xmlns:xlink", "http://www.w3.org/1999/xlink"), ("xmlns:xsi", XSI),
        ("xsi:schemaLocation", "http://www.loc.gov/METS/ http://www.loc.gov/standards/mets/mets.xsd"), ("OBJID", id), ("LABEL", label), ("TYPE", "ArchivalUnit"),
    ]);
    let when = |k: &'static str| a.units.iter().map(|(_, u)| iso(g(u, k))).filter(|d| !d.is_empty());
    let head = [("CREATEDATE", when("created_at").min()), ("LASTMODDATE", when("updated_at").max())];
    x.open("mets:metsHdr", &head.iter().filter_map(|(k, d)| Some((*k, d.as_deref()?))).collect::<Vec<_>>());
    x.open("mets:agent", &[("ROLE", "CREATOR"), ("TYPE", "OTHER"), ("OTHERTYPE", "SOFTWARE")]);
    x.leaf("mets:name", &[], "Pinakes");
    x.close();
    x.close();
    let mut files: Vec<Vec<[String; 4]>> = vec![];
    for (n, (_, u)) in a.units.iter().enumerate() {
        x.open("mets:dmdSec", &[("ID", &format!("DMD{n}"))]);
        x.open("mets:mdWrap", &[("MDTYPE", "DC"), ("MIMETYPE", "text/xml")]);
        x.open("mets:xmlData", &[]);
        dublin(&mut x, a, u);
        for _ in 0..3 { x.close(); }
        let mut mine: Vec<[String; 3]> = vec![];
        if !g(u, "iiif_manifest_url").is_empty() { mine.push(["application/ld+json".into(), g(u, "iiif_manifest_url").into(), "IIIF Manifest".into()]); }
        mine.extend(a.files(u).map(|f| [g(f, "mime").into(), percent(g(f, "file")), file_name(f).into()]));
        files.push(mine.into_iter().enumerate().map(|(i, [m, h, l])| [format!("FILE{n}_{i}"), m, h, l]).collect());
    }
    if files.iter().any(|f| !f.is_empty()) {
        x.open("mets:fileSec", &[]);
        x.open("mets:fileGrp", &[("USE", "documents")]);
        for [id, mime, href, _] in files.iter().flatten() {
            x.open("mets:file", &[("ID", id), ("MIMETYPE", mime)]);
            x.leaf("mets:FLocat", &[("LOCTYPE", "URL"), ("xlink:type", "simple"), ("xlink:href", href)], "");
            x.close();
        }
        x.close();
        x.close();
    }
    x.open("mets:structMap", &[("TYPE", "logical")]);
    if !one { x.open("mets:div", &[("TYPE", "Collection"), ("LABEL", label)]); }
    let base = x.open.len();
    for (n, (depth, u)) in a.units.iter().enumerate() {
        while x.open.len() > base + depth { x.close(); }
        x.open("mets:div", &[("TYPE", g(u, "level")), ("LABEL", g(u, "constructed_title")), ("DMDID", &format!("DMD{n}"))]);
        for [id, _, _, name] in &files[n] {
            x.open("mets:div", &[("TYPE", "Document"), ("LABEL", name)]);
            x.leaf("mets:fptr", &[("FILEID", id)], "");
            x.close();
        }
    }
    x.end()
}

// ---- RiC-O -----------------------------------------------------------------

/// A year, a month or a day with its type; what is none of them stays plain text.
fn ric_date(s: &str) -> Value {
    let typed = |v: String, t: &str| json!({ "@value": v, "@type": t });
    if let Ok(y) = s.parse::<i32>() { return typed(if y < 0 { format!("-{:04}", y.unsigned_abs()) } else { format!("{y:04}") }, "xsd:gYear"); }
    if NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() { return typed(s.into(), "xsd:date"); }
    if re!(r"^\d{4}-(0[1-9]|1[0-2])$").is_match(s) { return typed(s.into(), "xsd:gYearMonth"); }
    json!(s)
}
fn ric_range(r: &Row) -> Value {
    let mut d = Map::new();
    for (k, p) in [("date_start", "ric:hasBeginningDate"), ("date_end", "ric:hasEndDate")] {
        if !g(r, k).is_empty() { d.insert(p.into(), ric_date(g(r, k))); }
    }
    if d.is_empty() { return Value::Null; }
    d.insert("@type".into(), json!("ric:DateRange"));
    Value::Object(d)
}
/// The schemes a reader may follow: no `javascript:`, no `data:`.
fn followable(s: &str) -> bool {
    re!(r"(?i)^(https?|urn|ark|info|doi):[^\s\x00-\x1f\x7f]+$").is_match(s)
}
fn ids(v: Vec<String>) -> Value {
    if v.is_empty() { Value::Null } else { v.iter().map(|i| json!({ "@id": i })).collect() }
}

fn rico(c: &Connection, a: &Archive) -> Res<Vec<u8>> {
    let tongue = db::setting(c, "lingua")?.unwrap_or_else(|| "it".into());
    let mut graph: Vec<Value> = vec![];
    // what is empty is not said
    let mut node = |id: &str, kind: &str, label: &str, all: Vec<(&str, Value)>| {
        let mut m = Map::new();
        m.insert("@id".into(), json!(id));
        m.insert("@type".into(), json!(kind));
        if !label.is_empty() { m.insert("rdfs:label".into(), json!({ "@value": label, "@language": tongue })); }
        for (k, v) in all { if !v.is_null() && v != "" { m.insert(k.into(), v); } }
        graph.push(Value::Object(m));
    };
    let urn = |kind: &str, id: i64| if kind == "unita" { a.urn(id).to_string() } else {
        format!("urn:pinakes:{}:{id}", match kind { "soggetti" => "agent", "attivita" => "activity", _ => "place" })
    };
    let one = |kind: &str, r: &Row, k: &str| if num(r, k) > 0 { json!({ "@id": urn(kind, num(r, k)) }) } else { Value::Null };
    let place = |s: &str| if s.is_empty() { Value::Null } else { json!({ "@type": "ric:Place", "rdfs:label": s }) };
    let mut kids: HashMap<i64, Vec<String>> = HashMap::new();
    for (_, u) in &a.units { kids.entry(num(u, "parent_id")).or_default().push(urn("unita", num(u, "id"))); }
    for (_, u) in &a.units {
        let v = |k| g(u, k);
        let rights = v("rights_statement_url");
        let files: Vec<Value> = a.files(u).map(|f| json!({ "@type": "ric:Instantiation", "rdfs:label": file_name(f), "ric:identifier": g(f, "file"), "ric:type": g(f, "mime") })).collect();
        let ark = re!(r"(?i)^(?:ark:/)?(\d{5,}/\S+)$").captures(v("ark_identifier")).filter(|m| !m[1].split('/').any(|p| [".", ".."].contains(&p))).map(|m| format!("https://n2t.net/ark:/{}", &m[1]));
        let seen: Vec<String> = ark.into_iter().chain(Some(v("iiif_manifest_url").to_string()).filter(|s| followable(s))).collect();
        node(a.urn(num(u, "id")), if ["fonds", "series"].contains(&v("level")) { "ric:RecordSet" } else { "ric:Record" }, v("constructed_title"), vec![
            ("ric:title", json!(v("constructed_title"))),
            ("ric:hasOrHadTitle", if v("formal_title").is_empty() { Value::Null } else { json!({ "@type": "ric:Title", "rdfs:label": v("formal_title"), "ric:type": "formal" }) }),
            ("ric:identifier", json!(v("reference_code"))),
            ("ric:scopeAndContent", json!(v("scope_content"))),
            ("ric:hasExtent", json!(v("extent"))),
            ("ric:history", json!(v("archival_history"))),
            ("ric:structure", json!(v("arrangement_system"))),
            ("ric:accrualStatus", json!(v("accruals"))),
            ("ric:conditionsOfAccess", json!(v("access_conditions"))),
            ("ric:conditionsOfUse", json!(v("reproduction_rules"))),
            ("ric:isAssociatedWithDate", ric_range(u)),
            ("ric:isOrWasLocatedAt", place(v("physical_location"))),
            ("ric:language", match languages(u).as_slice() { [] => Value::Null, [l] => json!(l), l => json!(l) }),
            ("ric:isOrWasRegulatedBy", if followable(rights) { json!({ "@type": "ric:Rule", "owl:sameAs": { "@id": rights } }) } else { Value::Null }),
            ("ric:isOrWasIncludedIn", one("unita", u, "parent_id")),
            ("ric:hasOrHadPart", ids(kids.remove(&num(u, "id")).unwrap_or_default())),
            ("ric:hasOrHadInstantiation", if files.is_empty() { Value::Null } else { json!(files) }),
            ("rdfs:seeAlso", ids(seen)),
        ]);
    }
    for p in &a.agents {
        let v = |k| g(p, k);
        let names: Vec<Value> = [("parallel_forms", "parallel"), ("other_forms", "other")].iter().flat_map(|(k, t)| v(k).lines().map(text::trim).filter(|l| !l.is_empty()).map(move |l| json!({ "@type": "ric:Name", "rdfs:label": l, "ric:type": t }))).collect();
        let same = re!(r#"https?://[^\s"'<>,;]+"#).find_iter(v("external_refs")).map(|m| m.as_str().to_string()).collect();
        let day = |k| if v(k).is_empty() { Value::Null } else { ric_date(v(k)) };
        node(&urn("soggetti", num(p, "id")), match v("type") { "corporate" => "ric:CorporateBody", "family" => "ric:Family", _ => "ric:Person" }, v("authorised_form"), vec![
            ("ric:authorizedFormOfName", json!(v("authorised_form"))),
            ("ric:hasOrHadName", if names.is_empty() { Value::Null } else { json!(names) }),
            ("ric:beginningDate", day("birth_date")),
            ("ric:endDate", day("death_date")),
            ("ric:descriptiveNote", json!(v("dates_of_existence"))),
            ("ric:isOrWasLocatedAt", place(if v("place_of_origin").is_empty() { v("places") } else { v("place_of_origin") })),
            ("ric:history", json!(v("history"))),
            ("ric:performsOrPerformed", json!(v("functions"))),
            ("owl:sameAs", ids(same)),
        ]);
    }
    for t in &a.acts {
        let v = |k| g(t, k);
        let note = [v("description"), if v("is_ongoing") == "1" { "[ongoing]" } else { "" }].join("\n");
        node(&urn("attivita", num(t, "id")), "ric:Activity", v("title"), vec![
            ("ric:name", json!(v("title"))), ("ric:type", json!(v("activity_type"))), ("ric:descriptiveNote", json!(text::trim(&note))), ("ric:hasSource", json!(v("source_ref"))),
            ("ric:isAssociatedWithDate", ric_range(t)), ("ric:isOrWasPerformedBy", one("soggetti", t, "agent_id")), ("ric:isOrWasPartOf", one("attivita", t, "parent_id")),
        ]);
    }
    for t in &a.places {
        let v = |k| g(t, k);
        let at = match (v("latitude").parse::<f64>(), v("longitude").parse::<f64>()) {
            (Ok(y), Ok(x)) => json!({ "@type": "ric:CoordinateLocation", "ric:latitude": y, "ric:longitude": x }),
            _ => Value::Null,
        };
        let same = [("geonames_id", "https://www.geonames.org/", ""), ("wikidata_id", "https://www.wikidata.org/entity/", "Q"), ("tgn_id", "http://vocab.getty.edu/page/tgn/", "")].iter()
            .filter(|(k, _, q)| v(k).strip_prefix(q).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))).map(|(k, base, _)| format!("{base}{}", v(k))).collect();
        node(&urn("luoghi", num(t, "id")), "ric:Place", v("name"), vec![
            ("ric:name", json!(v("name"))), ("ric:type", json!(v("place_type"))), ("ric:descriptiveNote", json!(v("description"))), ("ric:hasOrHadCoordinate", at),
            ("ric:isAssociatedWithDate", ric_range(t)), ("ric:isOrWasIncludedIn", one("luoghi", t, "parent_id")), ("owl:sameAs", ids(same)),
        ]);
    }
    for (_, u) in &a.units {
        for (p, _, role) in a.names(u) {
            node(&format!("urn:pinakes:relation:{}-{}-{role}", num(u, "id"), num(p, "id")), "ric:Relation", "", vec![
                ("ric:relationType", json!(ROLES.iter().find(|r| r.0 == role).map_or("ric:isAssociatedWith", |r| r.2))),
                ("ric:relationHasSource", one("soggetti", p, "id")), ("ric:relationHasTarget", one("unita", u, "id")),
            ]);
        }
    }
    for r in &a.rels {
        let v = |k| g(r, k);
        node(&format!("urn:pinakes:relation:{}", v("id")), "ric:Relation", "", vec![
            ("ric:relationType", json!(v("ric_predicate"))), ("ric:relationHasSource", one(v("da_tipo"), r, "da_id")), ("ric:relationHasTarget", one(v("a_tipo"), r, "a_id")),
            ("ric:descriptiveNote", json!(v("qualifier"))), ("ric:certainty", json!(if v("certainty") == "certain" { "" } else { v("certainty") })),
            ("ric:hasSource", json!(v("source_ref"))), ("ric:isAssociatedWithDate", ric_range(r)),
        ]);
    }
    let context = json!({ "ric": "https://www.ica.org/standards/RiC/ontology#", "rdfs": "http://www.w3.org/2000/01/rdf-schema#", "xsd": "http://www.w3.org/2001/XMLSchema#", "owl": "http://www.w3.org/2002/07/owl#" });
    Ok(serde_json::to_vec_pretty(&json!({ "@context": context, "@graph": graph }))?)
}

/// `ids` empty: every unit, with every authority. A chosen unit brings everything under it.
pub fn export(c: &Connection, ids: &[i64], format: &str) -> Res<(String, &'static str, Vec<u8>)> {
    const XML: &str = "application/xml";
    let (ext, mime) = match format {
        "ead3" => ("ead3.xml", XML),
        "marcxml" => ("marc.xml", "application/marcxml+xml"),
        "danmarc2" => ("danmarc2.xml", "application/marcxml+xml"),
        "dc" => ("dc.xml", XML),
        "mets" => ("mets.xml", XML),
        "rico" => ("ric.json", "application/ld+json"),
        _ => return Err(Error::new(422, "Formato non riconosciuto.")),
    };
    let a = load(c, ids)?;
    let bytes = match format {
        "ead3" => ead3(&a),
        "marcxml" | "danmarc2" => marc(&a, format == "danmarc2"),
        "dc" => dc(&a),
        "mets" => mets(&a),
        _ => rico(c, &a)?,
    };
    let name = match ids {
        [_] => re!(r"[^A-Za-z0-9_-]+").replace_all(g(&a.units[0].1, "reference_code"), "_").into_owned(),
        _ => "archivio".into(),
    };
    Ok((format!("{name}.{ext}"), mime, bytes))
}

// ---- MARC, in --------------------------------------------------------------

struct Field { tag: String, ind1: char, subs: Vec<(char, String)> }

impl Field {
    fn get(&self, code: char) -> Option<&str> {
        self.subs.iter().find(|s| s.0 == code && !s.1.is_empty()).map(|s| s.1.as_str())
    }
}

#[derive(Default)]
struct Marc { line: usize, authority: bool, leader: String, control: HashMap<String, String>, fields: Vec<Field> }

impl Marc {
    fn all<'a, 't>(&'a self, tag: &'t str) -> impl Iterator<Item = &'a Field> + use<'a, 't> {
        self.fields.iter().filter(move |f| f.tag == tag)
    }
    fn one<'a>(&'a self, tag: &str, code: char) -> Option<&'a str> {
        self.all(tag).find_map(|f| f.get(code))
    }
    /// The field with this $a.
    fn noted<'a>(&'a self, tag: &str, a: &str) -> Option<&'a Field> {
        self.all(tag).find(|f| f.get('a') == Some(a))
    }
    fn ctl(&self, tag: &str) -> &str {
        self.control.get(tag).map_or("", |s| s.as_str())
    }
}

/// The records of the file, whatever prefix or envelope (OAI, SRU) they come in.
fn parse(xml: &[u8]) -> Res<Vec<Marc>> {
    use quick_xml::{events::Event, Reader};
    let bad = || Error::new(422, "Il file non è un MARCXML leggibile.");
    let big = || Error::new(413, "Il file è troppo grande.");
    if xml.len() > MAX_BYTES { return Err(big()); }
    let src = exchange::decode(xml).replace("\r\n", "\n").replace('\r', "\n");
    let mut rd = Reader::from_str(&src);
    let (mut out, mut rec, mut buf) = (vec![], None::<Marc>, String::new());
    let (mut at, mut line, mut depth, mut marc) = (0, 1, 0usize, false);
    // the tag of a control field, or the code of a subfield, being read
    let mut key = String::new();
    loop {
        let ev = rd.read_event().map_err(|_| bad())?;
        let pos = (rd.buffer_position() as usize).min(src.len());
        line += src.as_bytes()[at..pos].iter().filter(|b| **b == b'\n').count();
        at = pos;
        let (e, empty) = match ev {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::Text(t) => { buf.push_str(&t.decode().map_err(|_| bad())?); continue }
            Event::CData(t) => { buf.push_str(&t.decode().map_err(|_| bad())?); continue }
            Event::GeneralRef(r) => {
                match r.resolve_char_ref().map_err(|_| bad())? {
                    Some(ch) => buf.push(ch),
                    None => buf.push_str(quick_xml::escape::resolve_xml_entity(&r.decode().map_err(|_| bad())?).ok_or_else(bad)?),
                }
                continue;
            }
            Event::End(e) => {
                depth -= 1;
                match (e.local_name().as_ref(), rec.as_mut()) {
                    (b"leader", Some(m)) => m.leader = std::mem::take(&mut buf),
                    (b"controlfield", Some(m)) => { m.control.entry(std::mem::take(&mut key)).or_insert_with(|| std::mem::take(&mut buf)); }
                    (b"subfield", Some(m)) => if let (Some(f), Some(k)) = (m.fields.last_mut(), key.chars().next()) { f.subs.push((k, clean(&buf))); },
                    (b"record", Some(m)) => {
                        if !m.leader.is_empty() || !m.control.is_empty() || !m.fields.is_empty() { out.extend(rec.take()); }
                        if out.len() > MAX_RECORDS { return Err(big()); }
                    }
                    _ => {}
                }
                continue;
            }
            Event::DocType(_) => return Err(bad()),
            Event::Eof => break,
            _ => continue,
        };
        if !empty { depth += 1; }
        let attr = |n: &str| e.attributes().flatten().find(|a| a.key.as_ref() == n.as_bytes()).map(|a| String::from_utf8_lossy(&a.value).into_owned()).unwrap_or_default();
        buf.clear();
        match e.local_name().as_ref() {
            b"collection" => marc = true,
            b"record" if !empty => rec = Some(Marc { line, authority: attr("type") == "Authority", ..Default::default() }),
            b"datafield" => if let Some(m) = &mut rec { m.fields.push(Field { tag: attr("tag"), ind1: attr("ind1").chars().next().unwrap_or(' '), subs: vec![] }) },
            b"controlfield" => key = attr("tag"),
            b"subfield" => key = attr("code"),
            _ => {}
        }
    }
    if depth != 0 || (out.is_empty() && !marc) { return Err(bad()); }
    Ok(out)
}

/// A name with its role; `file` is the number of its authority record in the same file.
struct Link { kind: &'static str, name: String, dates: String, role: &'static str, file: String }
type Cols = Vec<(&'static str, Option<String>)>;
#[derive(Default)]
struct Unit {
    inst: String, code: String, title: String, level: String,
    /// Only the columns the file has a say in: the others stay as they are.
    cols: Cols,
    /// "(institution)code" of the unit above.
    above: String,
    links: Vec<Link>, bio: String, topics: Vec<String>, spots: Vec<String>,
}

fn known(all: &[&'static str], v: Option<&str>) -> Option<String> {
    v.map(|v| v.to_lowercase()).filter(|v| all.contains(&v.as_str()))
}
fn own(v: Option<&str>) -> Option<String> {
    v.filter(|s| !s.is_empty()).map(String::from)
}
fn day(v: Option<&str>) -> Option<String> {
    NaiveDate::parse_from_str(v?, "%Y-%m-%d").ok().map(|d| d.to_string())
}
/// An end that comes before the beginning is a mistake of the file.
fn years(s: Option<i64>, e: Option<i64>) -> [(&'static str, Option<String>); 2] {
    [("date_start", s.map(|y| y.to_string())), ("date_end", e.filter(|e| s.is_none_or(|s| *e >= s)).map(|y| y.to_string()))]
}
fn color(v: Option<&str>) -> Option<String> {
    let v = v?.to_lowercase();
    COLORS.iter().find(|c| c.0 == v || c.1 == v).map(|c| c.0.into())
}

fn links(m: &Marc) -> Vec<Link> {
    let tags = ["100", "110", "600", "610", "700", "710"];
    m.fields.iter().filter(|f| tags.contains(&f.tag.as_str())).filter_map(|f| {
        let said = f.get('e').unwrap_or("").to_lowercase();
        if f.tag == "700" && (f.get('4') == Some("pht") || said == "photographer") { return None; }
        let role = match f.tag.as_bytes()[0] { b'1' => "creator", b'6' => "subject", _ => ROLES.iter().find(|r| r.0 == said).map_or("associated", |r| r.0) };
        let kind = if f.tag.ends_with("10") { "corporate" } else if f.ind1 == '3' { "family" } else { "person" };
        let file = f.get('0').and_then(|s| s.strip_prefix("(PINAKES)")).unwrap_or("").into();
        Some(Link { kind, name: f.get('a')?.into(), dates: f.get('d').unwrap_or("").into(), role, file })
    }).collect()
}

fn from_danmarc(m: &Marc) -> Unit {
    let v = |t, c| own(m.one(t, c));
    let y = |c| m.one("008", c).and_then(year);
    let kind = m.one("245", 'm').map(|s| s.trim_matches(['[', ']']));
    let material = MATERIALS.iter().find(|x| Some(x.0) == kind).or_else(|| MATERIALS.iter().find(|x| Some(x.2) == m.one("009", 'g'))).unwrap_or(&MATERIALS[0]).0;
    let mut cols: Cols = vec![
        ("formal_title", v("241", 'a')), ("extent", v("300", 'a')), ("dimensions", v("300", 'c')), ("color_mode", color(m.one("300", 'b'))), ("scope_content", v("504", 'a')),
        ("language_codes", v("008", 'l')), ("archival_history", v("520", 'a')), ("acquisition_source", v("520", 'b')), ("access_conditions", v("513", 'a').or(v("518", 'a'))),
        ("reproduction_rules", v("518", 'b')), ("related_units", v("525", 'a')), ("finding_aids", v("526", 'a')), ("originals_location", v("529", 'a')), ("copies_location", v("529", 'b')),
        ("predominant_dates", v("501", 'a')), ("date_gaps", v("501", 'b')), ("arrangement_system", v("512", 'c')), ("physical_location", v("852", 'c')),
        ("registration_date", day(m.one("512", 'a').or(m.one("001", 'd')))), ("material_status", Some(known(&STATUSES, m.one("512", 'b')).unwrap_or_else(|| "unclassified".into()))),
        ("specific_material", Some(material.into())), ("photographer", v("245", 'e')), ("publisher", v("245", 'f')), ("collection_name", v("096", 'c')), ("local_classification", v("088", 'a').or(v("096", 'a'))),
    ];
    cols.extend(years(y('a'), y('z')));
    let level = m.one("008", 'c').map_or("", |c| LEVELS.iter().find(|l| l.1 == c).map_or("item", |l| l.0));
    Unit {
        inst: v("001", 'b').unwrap_or_else(|| "PINAKES".into()), code: v("001", 'a').unwrap_or_default(), title: v("245", 'a').unwrap_or_default(), level: level.into(),
        cols, above: v("014", 'a').unwrap_or_default(), links: links(m), ..Default::default()
    }
}

fn from_marc21(m: &Marc) -> Unit {
    let v = |t, c| own(m.one(t, c));
    let code = clean(m.ctl("001"));
    let inst = own(Some(&clean(m.ctl("003")))).or(v("040", 'a')).unwrap_or_else(|| "PINAKES".into());
    let mut title = v("245", 'a').unwrap_or_default();
    let ours = m.one("524", 'a') == Some(&citation(&title, &code, &inst));
    // the others end the title with the punctuation of the card
    if !ours { title = title.trim_end_matches([' ', '/', ':', ';', ',', '.']).into(); }
    let level = match (m.one("351", 'c').unwrap_or("").to_lowercase().as_str(), m.leader.as_bytes().get(7)) {
        ("fonds" | "collection" | "record group" | "subfonds" | "sub-fonds", _) => "fonds",
        ("series" | "subseries" | "sub-series", _) => "series",
        ("file" | "subfile" | "sub-file", _) => "file",
        ("item", _) | (_, Some(b'd')) => "item",
        (_, Some(b'c')) => "fonds",
        // nothing says it is an archival description: a book, most likely
        ("", _) => "",
        _ => "item",
    };
    let f008: Vec<char> = m.ctl("008").chars().collect();
    let part = |a: usize, b: usize| f008.get(a..b).map(|s| s.iter().collect::<String>()).unwrap_or_default();
    let coded = |a, b| Some(part(a, b)).filter(|s| s.bytes().all(|b| b.is_ascii_digit())).and_then(|s| year(&s));
    let said = m.one("245", 'f').unwrap_or("");
    let read = |r: &regex::Regex| r.captures(said).map(|c| (year(&c[1]), c.get(2).and_then(|e| year(e.as_str()))));
    // the text has the years the four places of 008 cannot hold; when it is not just years, 008 comes first
    let (s, e) = read(re!(r"^(-?\d{1,5})(?:\s*-\s*(-?\d{1,5}))?$")).filter(|(s, e)| s.is_some() && (e.is_none() || e > s))
        .or_else(|| Some((coded(7, 11), coded(11, 15))).filter(|d| d.0.is_some() || d.1.is_some())).or_else(|| read(re!(r"^\s*(-?\d{1,5})(?:\s*-\s*(-?\d{1,5}))?"))).unwrap_or((None, None));
    let mut langs: Vec<&str> = vec![];
    for (_, l) in m.all("041").flat_map(|f| &f.subs).filter(|s| s.0 == 'a' && !s.1.is_empty()) { if !langs.contains(&l.as_str()) { langs.push(l); } }
    let l008 = part(35, 38);
    if langs.is_empty() && l008.len() == 3 && l008.bytes().all(|b| b.is_ascii_lowercase()) && l008 != "und" { langs.push(&l008); }
    let material = m.all("655").filter_map(|f| f.get('a')).find_map(|t| MATERIALS.iter().find(|x| x.4 == t)).map_or("text", |x| x.0);
    let processed = m.noted("583", "processed");
    let mut cols: Cols = vec![
        ("formal_title", v("246", 'a')), ("extent", v("300", 'a')), ("dimensions", v("300", 'c')), ("color_mode", color(m.one("300", 'b'))), ("scope_content", v("520", 'a')),
        ("language_codes", own(Some(&langs.join(",")))), ("archival_history", v("561", 'a')), ("acquisition_source", v("541", 'a')), ("access_conditions", v("506", 'a')),
        ("reproduction_rules", v("540", 'a')), ("rights_statement_url", v("540", 'u')), ("related_units", v("544", 'n').or(v("544", 'a'))), ("finding_aids", v("555", 'a')),
        ("originals_location", v("535", 'a')), ("copies_location", v("530", 'a')), ("predominant_dates", v("245", 'g')), ("arrangement_system", v("351", 'b')),
        ("physical_location", v("852", 'c')), ("collection_name", v("852", 'b')), ("local_classification", v("090", 'a')), ("publisher", v("264", 'b')),
        ("ark_identifier", own(m.all("024").find(|f| f.ind1 == '8').and_then(|f| f.get('a')))), ("specific_material", Some(material.into())),
        ("photographer", own(m.all("700").find(|f| f.get('4') == Some("pht") || f.get('e') == Some("photographer")).and_then(|f| f.get('a')))),
        ("registration_date", day(processed.and_then(|f| f.get('c')))), ("material_status", Some(known(&STATUSES, processed.and_then(|f| f.get('l'))).unwrap_or_else(|| "unclassified".into()))),
        ("appraisal", own(m.noted("583", "appraised").and_then(|f| f.get('z')))),
    ];
    // MARC21 has one year only for a single date
    cols.extend(years(s, e.filter(|_| e != s)));
    // for anyone else 500 is any note at all
    if ours { cols.push(("date_gaps", v("500", 'a'))); }
    // what the web does not write: its silence says nothing
    let more: Cols = vec![
        ("accruals", known(&ACCRUALS, m.one("584", 'a'))), ("version_note", v("562", 'c')), ("iiif_manifest_url", own(m.all("856").find(|f| f.get('q') == Some("application/ld+json")).and_then(|f| f.get('u')))),
        ("published", m.noted("583", "unpublished").map(|_| "0".into())),
        ("updated_at", NaiveDateTime::parse_from_str(m.ctl("005").split('.').next().unwrap_or(""), "%Y%m%d%H%M%S").ok().map(|d| d.to_string())),
    ];
    cols.extend(more.into_iter().filter(|c| c.1.is_some()));
    let terms = |tag: &str| m.all(tag).filter(|_| ours).filter_map(|f| own(f.get('a'))).collect();
    Unit {
        above: v("773", 'w').unwrap_or_default(), links: links(m), bio: v("545", 'a').unwrap_or_default(), topics: terms("650"), spots: terms("651"),
        inst, code, title, level: level.into(), cols,
    }
}

/// The day the record was made, from 008: two figures of the year only.
fn entered(m: &Marc) -> Option<String> {
    let s = m.ctl("008").get(..6)?;
    let d = [20, 19].iter().find_map(|c| NaiveDate::parse_from_str(&format!("{c}{s}"), "%Y%m%d").ok().filter(|d| *d <= chrono::Utc::now().date_naive()))?;
    Some(format!("{d} 00:00:00"))
}

/// Finds the authority or makes it; the second value is true when it is new. What is written already is not touched.
fn agent(c: &Connection, kind: &str, name: &str, dates: &str, cols: &[(&'static str, Option<String>)]) -> Res<(i64, bool)> {
    let same: Vec<(i64, String)> = c.prepare_cached("SELECT id, coalesce(dates_of_existence, '') FROM archivio_soggetti WHERE type = ? AND authorised_form = ? ORDER BY id")?.query_map([kind, name], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    // two of the same name with different dates are two people
    let hit = same.iter().find(|s| text::trim(&s.1) == dates).or_else(|| same.iter().find(|s| dates.is_empty() || s.1.is_empty())).map(|s| s.0);
    let id = match hit {
        Some(i) => i,
        None => { c.execute("INSERT INTO archivio_soggetti (type, authorised_form) VALUES (?, ?)", [kind, name])?; c.last_insert_rowid() }
    };
    let mut wrote = hit.is_none();
    for (k, v) in cols.iter().map(|(k, v)| (*k, v.as_deref())).chain([("dates_of_existence", Some(dates))]) {
        let Some(v) = v.filter(|v| !v.is_empty()) else { continue };
        wrote |= c.prepare_cached(&format!("UPDATE archivio_soggetti SET {k} = ? WHERE id = ? AND coalesce({k}, '') = ''"))?.execute(params![v, id])? > 0;
    }
    if wrote { archives::index(c, archives::by_short("soggetti")?, id)?; }
    Ok((id, hit.is_none()))
}

fn save_agent(c: &Connection, m: &Marc) -> Res<(i64, bool)> {
    let v = |t, c| own(m.one(t, c));
    let field = m.all("110").chain(m.all("100")).find(|f| f.get('a').is_some()).ok_or_else(missing)?;
    let kind = if field.tag == "110" { "corporate" } else if field.ind1 == '3' { "family" } else { "person" };
    let forms = |other: bool| own(Some(&m.all("400").filter(|f| (f.get('i') == Some("other")) == other).filter_map(|f| f.get('a')).collect::<Vec<_>>().join("\n")));
    let (bio, context) = (v("678", 'a').unwrap_or_default(), v("678", 'b'));
    let history = context.as_ref().and_then(|x| bio.strip_suffix(x.as_str())).unwrap_or(&bio);
    let mut cols: Cols = vec![
        ("parallel_forms", forms(false)), ("other_forms", forms(true)), ("history", own(Some(text::trim(history)))), ("general_context", context), ("places", v("370", 'a')),
        ("place_of_origin", v("370", 'g')), ("birth_date", v("046", 'f')), ("death_date", v("046", 'g')), ("gender", known(&GENDERS, m.one("375", 'a'))), ("external_refs", v("856", 'u')),
    ];
    cols.extend(AGENT_NOTES.iter().map(|(t, k)| (*k, v(t, 'a'))));
    agent(c, kind, field.get('a').unwrap_or(""), field.get('d').unwrap_or(""), &cols)
}

/// Relates a unit to an activity or a place of this name, unless it is already.
fn relate(c: &Connection, unit: i64, kind: &str, table: &str, col: &str, predicate: &str, name: &str) -> Res<()> {
    let id = match c.query_row(&format!("SELECT id FROM {table} WHERE {col} = ? ORDER BY id LIMIT 1"), [name], |r| r.get(0)).optional()? {
        Some(i) => i,
        None => {
            c.execute(&format!("INSERT INTO main.{table} ({col}) VALUES (?)"), [name])?;
            let id = c.last_insert_rowid();
            archives::index(c, archives::by_short(table.trim_start_matches("archivio_"))?, id)?;
            id
        }
    };
    c.execute("INSERT INTO archivio_relazioni (da_tipo, da_id, a_tipo, a_id, ric_predicate) SELECT 'unita', ?1, ?2, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM archivio_relazioni WHERE (da_tipo = 'unita' AND da_id = ?1 AND a_tipo = ?2 AND a_id = ?3) OR (a_tipo = 'unita' AND a_id = ?1 AND da_tipo = ?2 AND da_id = ?3))", params![unit, kind, id, predicate])?;
    Ok(())
}

fn missing() -> Error {
    Error::new(422, "Mancano la segnatura, il titolo o il livello.")
}

fn find(c: &Connection, inst: &str, code: &str) -> Res<Option<i64>> {
    Ok(c.prepare_cached("SELECT id FROM archivio_unita WHERE institution_code = ? AND reference_code = ?")?.query_row([inst, code], |r| r.get(0)).optional()?)
}

/// Writes one unit with its names; gives its number, whether it is new and how many authorities it added.
fn save_unit(c: &Connection, m: &Marc, u: &Unit, order: i64, files: &HashMap<&str, i64>) -> Res<(i64, bool, i64)> {
    if u.code.is_empty() || u.title.is_empty() || u.level.is_empty() { return Err(missing()); }
    let was = find(c, &u.inst, &u.code)?;
    let id = match was {
        Some(i) => i,
        None => {
            c.execute("INSERT INTO archivio_unita (institution_code, reference_code, level, constructed_title, ordine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, coalesce(?6, datetime('now')))", params![u.inst, u.code, u.level, u.title, order, entered(m)])?;
            c.last_insert_rowid()
        }
    };
    let mut set = vec![("level", Some(u.level.clone())), ("constructed_title", Some(u.title.clone()))];
    set.extend(u.cols.iter().cloned());
    if !set.iter().any(|s| s.0 == "updated_at") { set.push(("updated_at", Some(chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()))); }
    let names = set.iter().map(|s| format!("{} = ?", s.0)).collect::<Vec<_>>().join(", ");
    c.prepare_cached(&format!("UPDATE archivio_unita SET {names} WHERE id = {id}"))?.execute(params_from_iter(set.iter().map(|s| &s.1)))?;
    archives::index(c, archives::by_short("unita")?, id)?;
    let mut added = 0;
    for (i, l) in u.links.iter().enumerate() {
        let there = match files.get(l.file.as_str()) {
            Some(i) => c.query_row("SELECT id FROM archivio_soggetti WHERE id = ? AND type = ? AND authorised_form = ?", params![i, l.kind, l.name], |r| r.get(0)).optional()?,
            None => None,
        };
        // the biography in 545 is that of the main creator, the first name of the record
        let bio = if i == 0 && l.role == "creator" { own(Some(&u.bio)) } else { None };
        let who = match there {
            Some(i) => i,
            None => { let (who, new) = agent(c, l.kind, &l.name, &l.dates, &[("history", bio)])?; added += i64::from(new); who }
        };
        c.execute("INSERT OR IGNORE INTO archivio_ruoli (unita_id, soggetto_id, role) VALUES (?, ?, ?)", params![id, who, l.role])?;
    }
    for t in &u.topics { relate(c, id, "attivita", "archivio_attivita", "title", "ric:resultsOrResultedFrom", t)?; }
    for t in &u.spots { relate(c, id, "luoghi", "archivio_luoghi", "name", "ric:isAssociatedWithPlace", t)?; }
    Ok((id, was.is_none(), added))
}

/// "(institution)code": both may have brackets of their own.
fn above(c: &Connection, r: &str, inst: &str) -> Res<Option<i64>> {
    if let Some(s) = r.strip_prefix('(') {
        for (i, _) in s.match_indices(')') {
            if let Some(id) = find(c, s[..i].trim(), s[i + 1..].trim())? { return Ok(Some(id)); }
        }
    }
    find(c, inst, r)
}

/// Runs `f` so that when it fails nothing of it is left.
fn whole<T>(c: &Connection, name: &str, f: impl FnOnce() -> Res<T>) -> Res<T> {
    c.execute_batch(&format!("SAVEPOINT {name}"))?;
    let r = f();
    if r.is_err() { c.execute_batch(&format!("ROLLBACK TO {name}"))?; }
    c.execute_batch(&format!("RELEASE {name}"))?;
    r
}

fn run(c: &Connection, all: &[Marc]) -> Res<Value> {
    let (mut new, mut upd, mut people) = (0, 0, 0);
    let (mut errors, mut sample, mut done) = (vec![], vec![], vec![]);
    let mut fail = |line: usize, e: Error| errors.push(json!({ "riga": line, "errore": e.msg }));
    let is_agent = |m: &Marc| m.authority || m.leader.as_bytes().get(6) == Some(&b'z');
    // first the authorities, wherever they are in the file: the names of the units find them complete
    let mut files: HashMap<&str, i64> = HashMap::new();
    for m in all.iter().filter(|m| is_agent(m)) {
        match whole(c, "record", || save_agent(c, m)) {
            Ok((id, n)) => { people += i64::from(n); files.insert(m.ctl("001"), id); }
            Err(e) => fail(m.line, e),
        }
    }
    let last: i64 = c.query_row("SELECT coalesce(max(ordine), 0) FROM archivio_unita", [], |r| r.get(0))?;
    for (n, m) in all.iter().filter(|m| !is_agent(m)).enumerate() {
        // danMARC2 has 001 and 008 as data fields, and no leader
        let u = if m.leader.is_empty() && m.ctl("001").is_empty() { from_danmarc(m) } else { from_marc21(m) };
        match whole(c, "record", || save_unit(c, m, &u, last + 1 + n as i64, &files)) {
            Ok((id, fresh, added)) => {
                if fresh { new += 1 } else { upd += 1 }
                people += added;
                if sample.len() < 20 { sample.push(json!({ "reference_code": u.code, "constructed_title": u.title, "level": u.level, "nuovo": fresh })); }
                if !u.above.is_empty() { done.push((id, m.line, u.above, u.inst)); }
            }
            Err(e) => fail(m.line, e),
        }
    }
    // the tree at the end: whoever is above may come after
    let mut up: HashMap<i64, Option<i64>> = c.prepare("SELECT id, parent_id FROM archivio_unita")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut moves = vec![];
    for (id, line, r, inst) in done {
        // whoever exported a branch alone names a unit that is not here
        if let Some(p) = above(c, &r, &inst)? { moves.push((id, line, p)); }
    }
    // a move can be impossible only until another is made: again, as long as something moves, from the other end
    // each time (a branch turned around is done in two), and with an end for a file made to keep this busy
    let mut steps = 0;
    while !moves.is_empty() {
        let before = moves.len();
        let mut stuck = vec![];
        for (id, line, p) in moves {
            let mut chain = std::iter::successors(Some(p), |i| up.get(i).copied().flatten());
            if chain.by_ref().take(MAX_DEPTH).any(|i| { steps += 1; i == id }) || chain.next().is_some() { stuck.push((id, line, p)); continue; }
            c.prepare_cached("UPDATE archivio_unita SET parent_id = ? WHERE id = ?")?.execute([p, id])?;
            up.insert(id, Some(p));
        }
        moves = stuck;
        if moves.len() == before || steps > MAX_STEPS { break; }
        moves.reverse();
    }
    moves.sort_by_key(|m| m.1);
    for (_, line, _) in moves { fail(line, Error::new(422, "Il livello superiore indicato sta sotto questa stessa unità.")); }
    Ok(json!({ "nuovi": new, "aggiornati": upd, "soggetti": people, "errori": errors, "anteprima": sample }))
}

/// Reads MARC21 or danMARC2, also mixed. With `dry` the same work is done and undone, so the count is the true one.
pub fn import(c: &Connection, xml: &[u8], dry: bool) -> Res<Value> {
    let all = parse(xml)?;
    if !dry { return whole(c, "archivio", || run(c, &all)); }
    c.execute_batch("SAVEPOINT archivio")?;
    let r = run(c, &all);
    c.execute_batch("ROLLBACK TO archivio; RELEASE archivio")?;
    r
}
