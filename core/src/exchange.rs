//! Files in and out: the CSV that Pinakes on the web imports, LibraryThing, full backups.
use crate::{digital, archives, attachments, catalog, fields, tags, types, copies::{self, Temp}, db, isbn, lang, media, names, sealed, text, App, Error, Reply, Req, Res};
use rusqlite::{OptionalExtension, params, Connection};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, io::{Cursor, Read, Seek, Write}, path::Path};

/// Header names other programs use, as Pinakes reads them (CsvImportController::mapColumnHeaders).
const HEADERS: [(&str, &[&str]); 31] = [
    ("id", &["id"]),
    ("external_id", &["book id", "book_id", "bookid", "codice", "code"]),
    ("isbn10", &["isbn10", "isbn 10", "isbn-10", "isbn_10"]),
    ("isbn13", &["isbn13", "isbn 13", "isbn-13", "isbn_13", "isbn", "isbns"]),
    ("ean", &["ean", "ean13", "ean-13", "ean_13", "barcode"]),
    ("titolo", &["titolo", "title", "título", "titre", "titel"]),
    ("sottotitolo", &["sottotitolo", "subtitle", "subtítulo", "sous-titre", "untertitel"]),
    ("sort_character", &["sort character", "sort_char", "sortchar", "sort key"]),
    ("primary_author", &["primary author", "primary_author"]),
    ("secondary_author", &["secondary author", "secondary_author", "other authors"]),
    ("autori", &["autori", "autore", "author", "authors", "autor", "auteur"]),
    ("co_autori", &["co_autori", "co-autori", "coautori", "co-autore", "co-authors", "coauthors", "co-author"]),
    ("editore", &["editore", "publisher", "editorial", "éditeur", "verlag"]),
    ("anno_pubblicazione", &["anno_pubblicazione", "anno", "year", "date", "publication year", "año", "année", "jahr"]),
    ("lingua", &["lingua", "language", "languages", "idioma", "langue", "sprache"]),
    ("edizione", &["edizione", "edition", "edición", "édition", "ausgabe"]),
    ("numero_pagine", &["numero_pagine", "pagine", "pages", "page count", "páginas", "seiten"]),
    ("genere", &["genere", "genre", "género", "category", "categoria"]),
    ("descrizione", &["descrizione", "description", "descripción", "summary", "riassunto", "abstract"]),
    ("formato", &["formato", "format", "media", "binding", "physical description"]),
    ("tipo_media", &["tipo_media", "media_type", "type", "medientyp"]),
    ("record_type", &["record_type", "record type", "record-type", "recordtype"]),
    ("prezzo", &["prezzo", "price", "precio", "prix", "preis", "list price", "purchase price"]),
    ("copie_totali", &["copie_totali", "copie", "copies", "quantity", "quantità", "cantidad"]),
    ("collana", &["collana", "series", "collection", "collections", "colección", "reihe"]),
    ("numero_serie", &["numero_serie", "series number", "number in series", "número de serie", "numéro de série"]),
    ("traduttore", &["traduttore", "translator", "traductor", "traducteur", "übersetzer"]),
    ("illustratore", &["illustratore", "illustrator", "ilustrador", "illustrateur", "zeichner"]),
    ("curatore", &["curatore", "editor", "curator", "edited by", "herausgeber"]),
    ("colorista", &["colorista", "colorist", "colourist"]),
    ("parole_chiave", &["parole_chiave", "parole chiave", "keywords", "tags", "palabras clave", "mots-clés", "schlagwörter", "subjects"]),
];
const HEADERS_MORE: [(&str, &[&str]); 2] = [
    ("classificazione_dewey", &["classificazione_dewey", "dewey", "dewey decimal", "dewey classification", "dewey wording", "lc classification", "call number", "other call number"]),
    ("is_desiderata", &["is_desiderata", "desiderata", "wanted", "wunschbuch", "recherché", "ønsket"]),
];
/// Columns of a list kept at home, which Pinakes on the web does not read.
const HOME: [(&str, &[&str]); 61] = [
    ("titolo", &["album", "film", "opera", "titolo del libro", "book title", "name"]), ("autori", &["artista", "artisti", "artist", "regia", "regista", "director", "autore/i", "scrittore", "forfatter", "kunstner"]), ("editore", &["casa editrice", "etichetta", "label", "etichetta discografica", "forlag"]),
    ("isbn13", &["codice isbn", "isbn/ean", "ean/isbn", "codice a barre", "isbn code"]), ("anno_pubblicazione", &["anno di pubblicazione", "anno pubblicazione", "år"]), ("tipo_media", &["tipo", "supporto", "kind"]),
    ("stanza", &["stanza", "room", "pièce", "zimmer", "rum"]), ("scaffale", &["scaffale", "libreria", "posizione", "collocazione", "bookcase", "shelf", "location", "étagère", "regal", "reol"]), ("mensola", &["mensola", "ripiano", "tablette", "fach", "hylde"]),
    ("rating", &["rating", "voto", "valutazione", "stelle", "stars", "bewertung", "vurdering"]), ("stato_lettura", &["stato_lettura", "stato lettura", "stato", "letto", "read", "status", "lu", "gelesen", "læst"]), ("date_read", &["date_read", "data lettura", "letto il", "finito il", "date read", "read on"]),
    ("review", &["review", "recensione"]), ("private_comment", &["private_comment", "note", "notes", "commento", "commenti", "notizen", "noter"]), ("data_acquisizione", &["data_acquisizione", "data acquisto", "acquistato il", "acquired", "purchase date"]), ("from_where", &["from_where", "provenienza"]),
    ("preferito", &["preferito", "preferiti", "favorite", "favourite"]), ("numero_catalogo", &["numero_catalogo", "numero di catalogo", "catalog number", "catno"]), ("interpreti", &["interpreti", "cast", "attori"]), ("tracce", &["tracce", "tracks", "tracklist"]),
    ("durata_minuti", &["durata_minuti", "durata", "duration"]), ("paese", &["paese", "country"]),
    ("date_started", &["date_started", "iniziato il", "date started"]), ("condition_lt", &["condition_lt", "condizioni", "condition"]), ("value", &["value", "valore"]),
    ("pagina_corrente", &["pagina_corrente"]), ("avanzamento_in", &["avanzamento_in"]),
    ("proprietario", &["proprietario", "di chi è", "owner"]), ("firmata", &["firmata", "autografata", "autografato", "signed"]), ("dedica", &["dedica", "inscription"]), ("non_prestare", &["non_prestare", "non prestare"]), ("non_pubblicare", &["non_pubblicare", "non pubblicare"]),
    ("sceneggiatore", &["sceneggiatore", "sceneggiatura", "scriptwriter", "scénariste"]), ("disegnatore", &["disegnatore", "disegni", "penciller", "penciler", "dessinateur"]), ("inchiostratore", &["inchiostratore", "chine", "inker", "encreur"]), ("letterista", &["letterista", "lettering", "letterer", "lettreur"]),
    ("piattaforma", &["piattaforma", "platform", "plateforme", "plattform"]), ("giocatori", &["giocatori", "players", "joueurs", "spieler", "spillere"]), ("personaggi", &["personaggi", "characters", "personnages", "figuren", "figurer"]), ("arco", &["arco", "arco narrativo", "story arc"]),
    ("classificazione_eta", &["classificazione_eta", "età consigliata", "età", "age"]), ("tag", &["tag", "i miei tag"]),
    // the names this program gives them: other words are too common to be sure
    ("tipo_acquisizione", &["tipo_acquisizione"]), ("original_languages", &["original_languages"]), ("issn", &["issn"]), ("peso", &["peso"]), ("dimensioni", &["dimensioni"]), ("data_pubblicazione", &["data_pubblicazione"]), ("physical_description", &["physical_description"]), ("lc_classification", &["lc_classification"]), ("other_call_number", &["other_call_number"]), ("lccn", &["lccn"]), ("oclc", &["oclc"]),
    ("barcode", &["barcode_etichetta"]), ("bcid", &["bcid"]), ("work_id", &["work_id"]), ("source", &["source"]), ("file_url", &["file_url"]), ("audio_url", &["audio_url"]), ("comment", &["comment"]), ("note_varie", &["note_varie"]),
];
/// Role in the catalogue, CSV column, label LibraryThing readers understand.
const ROLES: [(&str, &str, &str); 9] = [
    ("co-autore", "co_autori", "Co-author"), ("traduttore", "traduttore", "Translator"), ("illustratore", "illustratore", "Illustrator"),
    ("curatore", "curatore", "Editor"), ("colorista", "colorista", "Colorist"),
    ("sceneggiatore", "sceneggiatore", "Scriptwriter"), ("disegnatore", "disegnatore", "Penciller"), ("inchiostratore", "inchiostratore", "Inker"), ("letterista", "letterista", "Letterer"),
];
/// Pinakes on the web has not the roles of the comics: there who wrote is an author and who drew an illustrator.
fn on_web(role: &str) -> &str { match role { "sceneggiatore" => "co-autore", "disegnatore" | "inchiostratore" | "letterista" => "illustratore", r => r } }

pub fn header(h: &str) -> String {
    let l = text::trim(h).to_lowercase();
    HEADERS.iter().chain(&HEADERS_MORE).chain(&HOME).find(|(_, v)| v.contains(&l.as_str())).map(|(k, _)| k.to_string()).unwrap_or_else(|| h.to_string())
}

/// Whether a column with this name is already a field of the application, in some language.
pub fn known(h: &str) -> bool {
    let l = text::trim(h).to_lowercase();
    HEADERS.iter().chain(&HEADERS_MORE).chain(&HOME).any(|(k, v)| *k == l || v.contains(&l.as_str())) || ["raccolte", "altre_copie", "luogo_pubblicazione"].contains(&l.as_str())
}

pub fn escape_formula(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.into() }
}
pub fn unescape_formula(s: &str) -> &str {
    match s.strip_prefix('\'') {
        Some(r) if r.starts_with(['=', '+', '-', '@', '\t', '\r']) => r,
        _ => s,
    }
}

/// UTF-8, UTF-16 (LibraryThing's own exports) or the Windows code page of old spreadsheets.
pub fn decode(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>());
    if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) {
        return wide(r, u16::from_le_bytes);
    }
    if let Some(r) = b.strip_prefix(&[0xfe, 0xff]) {
        return wide(r, u16::from_be_bytes);
    }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.into(),
        Err(_) => {
            const HI: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
            b.iter().map(|c| if (0x80..0xa0).contains(c) { HI[(*c - 0x80) as usize] } else { *c as char }).collect()
        }
    }
}

pub fn delimiter(s: &str) -> Option<u8> {
    let best = |l: &str| b";,\t".iter().copied().map(|d| (l.bytes().filter(|c| *c == d).count(), d)).fold((0, b';'), |a, b| if b.0 > a.0 { b } else { a });
    let (n, d) = best(s.lines().next().unwrap_or(""));
    (n > 0).then_some(d)
}

#[derive(Debug, Clone)]
pub struct Loan { who: String, from: Option<String>, due: Option<String>, back: Option<String> }

#[derive(Default)]
pub struct Row {
    pub id: Option<i64>,
    pub external: Option<i64>,
    /// What goes to `catalog::save`, only the cells that say something.
    pub book: Map<String, Value>,
    pub authors: Vec<String>,
    pub roles: HashMap<&'static str, Vec<String>>,
    pub publishers: Vec<String>,
    pub genre: Option<String>,
    /// Room, bookcase, shelf.
    pub shelf: Option<[String; 3]>,
    pub loan: Option<Loan>,
    pub tags: Vec<String>,
    /// The fields made at home, by number, and the kind as the file calls it.
    pub own: Map<String, Value>,
    pub kind: Option<String>,
}

/// What an import may change on books already here. New books always take every column.
pub struct Families(Option<Vec<String>>);

/// Family -> what it covers.
const FAMILIES: [(&str, &[&str]); 23] = [
    ("autori", &["principale"]), ("contributori", &["co-autore", "traduttore", "illustratore", "curatore", "colorista", "sceneggiatore", "disegnatore", "inchiostratore", "letterista"]), ("editore", &["editori"]), ("genere", &["genere_id"]),
    ("parole_chiave", &["parole_chiave"]), ("descrizione", &["descrizione"]), ("isbn", &["isbn10", "isbn13"]), ("ean", &["ean"]), ("titolo", &["titolo"]), ("sottotitolo", &["sottotitolo"]),
    ("anno", &["anno_pubblicazione"]), ("lingua", &["lingua", "original_languages"]), ("edizione", &["edizione"]), ("pagine", &["numero_pagine"]), ("formato", &["formato", "tipo_media"]),
    ("prezzo", &["prezzo", "value"]), ("collana", &["collana", "numero_serie"]), ("dewey", &["classificazione_dewey"]),
    ("posizione", &["posizione_id"]), ("supporto", &["numero_catalogo", "tracce", "interpreti", "durata_minuti", "paese", "piattaforma", "giocatori", "personaggi", "arco", "classificazione_eta"]), ("tag", &["tag"]), ("campi", &["campi"]),
    ("personali", &["stato_lettura", "rating", "date_read", "date_started", "pagina_corrente", "avanzamento_in", "review", "private_comment", "data_acquisizione", "from_where", "condition_lt", "preferito", "proprietario", "firmata", "dedica", "non_prestare", "non_pubblicare"]),
];

impl Families {
    pub const ALL: Families = Families(Some(vec![]));
    /// `aggiorna=0` skips the books already here; `campi=titolo,anno` limits what changes.
    pub fn from(r: &Req) -> Self {
        if r.q("aggiorna") == "0" { return Families(None); }
        if !r.query.contains_key("campi") { return Families::ALL; }
        let on: Vec<&str> = r.q("campi").split(',').collect();
        Families(Some(FAMILIES.iter().filter(|(f, _)| !on.contains(f)).flat_map(|(_, k)| k.iter().map(|k| k.to_string())).collect()))
    }
    fn update(&self) -> bool { self.0.is_some() }
    fn allows(&self, k: &str) -> bool { !self.0.as_ref().is_some_and(|off| off.iter().any(|x| x == k)) }
}

/// The families in which two states of an item differ.
fn differing(a: &Value, b: &Value) -> impl Iterator<Item = &'static str> {
    let who = |x: &Value, role: &str| -> Vec<Value> { x["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == role).map(|a| a["id"].clone()).collect() };
    let houses = |x: &Value| -> Vec<Value> { x["editori"].as_array().into_iter().flatten().map(|e| e["id"].clone()).collect() };
    let same = move |a: &Value, b: &Value, k: &str| match k {
        "editori" => houses(a) == houses(b),
        k if catalog::ROLES.contains(&k) => who(a, k) == who(b, k),
        k => a[k] == b[k],
    };
    FAMILIES.iter().filter(|(_, keys)| !keys.iter().all(|k| same(a, b, k))).map(|(f, _)| *f).collect::<Vec<_>>().into_iter()
}

type Cells = HashMap<String, String>;

pub(crate) fn yes(s: &str) -> bool {
    ["1", "true", "yes", "y", "si", "sì", "sí", "oui", "ja"].contains(&text::trim(s).to_lowercase().as_str())
}
fn reading(s: &str) -> Option<&'static str> {
    Some(match text::trim(s).to_lowercase().replace(['_', '-'], " ").as_str() {
        "letto" | "read" | "finito" | "finished" | "lu" | "gelesen" | "læst" | "x" => "letto",
        "in lettura" | "lettura in corso" | "reading" | "currently reading" | "en cours" | "lese ich" | "læser" => "in_lettura",
        "da leggere" | "non letto" | "to read" | "unread" | "no" | "à lire" | "ungelesen" | "ulæst" => "da_leggere",
        "abbandonato" | "did not finish" | "dnf" | "abandoned" | "abandonné" | "abgebrochen" | "opgivet" => "abbandonato",
        s if yes(s) => "letto",
        _ => return None,
    })
}

/// A row of a CSV with canonical column names.
pub fn csv_row(c: &Cells) -> Res<Row> {
    let get = |k: &str| c.get(k).map(|s| text::trim(unescape_formula(s))).filter(|s| !s.is_empty() && *s != "0");
    let kind = get("record_type").or(get("tipo_media")).unwrap_or("").to_lowercase();
    if ["article", "articolo", "journal_article", "newspaper_article", "book_chapter"].contains(&kind.as_str()) {
        return Err(Error::new(422, "La riga descrive un articolo, non un libro."));
    }
    let mut r = Row { id: get("id").and_then(|s| s.parse().ok()), external: get("external_id").and_then(|s| s.parse().ok()), ..Default::default() };
    for k in ["titolo", "sottotitolo", "edizione", "descrizione", "formato", "collana", "numero_serie", "parole_chiave", "classificazione_dewey", "review", "private_comment", "from_where", "condition_lt", "proprietario", "dedica", "numero_catalogo", "interpreti", "tracce", "paese", "piattaforma", "giocatori", "personaggi", "arco", "classificazione_eta", "tipo_acquisizione", "original_languages", "dimensioni"] {
        if let Some(v) = get(k) { r.book.insert(k.into(), json!(v)); }
    }
    if let Some(v) = get("issn").filter(|v| re!(r"(?i)^\s*[0-9]{4}[-\s]?[0-9]{3}[0-9X]\s*$").is_match(v)) { r.book.insert("issn".into(), json!(v)); }
    if let Some(v) = get("peso").and_then(|v| catalog::price(v).ok().flatten()).filter(|v| *v >= 0.0) { r.book.insert("peso".into(), json!(v)); }
    let extra: Map<String, Value> = catalog::DETAILS.iter().filter_map(|k| get(k).filter(|v| !k.ends_with("_url") || v.starts_with("https://") || v.starts_with("http://")).map(|v| (k.to_string(), json!(v)))).collect();
    if !extra.is_empty() { r.book.insert("extra".into(), Value::Object(extra)); }
    // an ISBN in the wrong column still names the same edition
    let id = |k| get(k).map(isbn::clean)
        // a spreadsheet takes an ISBN for a number and eats its leading zero
        .map(|s| if s.len() == 9 && isbn::is_valid(&format!("0{s}")) { format!("0{s}") } else { s })
        // the barcode of a record in the column of the codes; one that lost its zero has eleven digits
        .map(|s| if s.len() == 11 { isbn::normalize_ean(&format!("0{s}")).unwrap_or(s) } else if s.len() == 12 { isbn::normalize_ean(&s).unwrap_or(s) } else { s })
        .filter(|s| isbn::is_valid(s) || (s.len() == 13 && isbn::normalize_ean(s).is_some()));
    for v in [id("isbn10"), id("isbn13")].into_iter().flatten() {
        let k = if v.len() == 10 { "isbn10" } else if isbn::is_isbn13(&v) && (v.starts_with("978") || v.starts_with("979")) { "isbn13" } else { "ean" };
        r.book.entry(k).or_insert(json!(v));
    }
    if let Some(e) = c.get("ean").and_then(|s| isbn::normalize_ean(unescape_formula(s))) { r.book.insert("ean".into(), json!(e)); }
    for k in ["anno_pubblicazione", "numero_pagine", "copie_totali"] {
        let v = get(k).and_then(|s| re!(r"^-?\d{1,9}").find(s).map(|m| m.as_str().to_string())).and_then(|s| s.parse::<i64>().ok());
        if let Some(v) = v.filter(|v| k == "anno_pubblicazione" || *v > 0) { r.book.insert(k.into(), json!(if k == "copie_totali" { v.min(2000) } else { v })); }
    }
    if let Some(l) = get("lingua") { r.book.insert("lingua".into(), json!(lang::normalize(l))); }
    r.kind = get("tipo_media").map(text::collapse);
    r.tags = get("tag").unwrap_or("").split(';').map(text::collapse).filter(|t| !t.is_empty()).collect();
    if let Some(p) = catalog::price(get("prezzo").unwrap_or(""))? { r.book.insert("prezzo".into(), json!(p)); }
    if c.get("is_desiderata").is_some_and(|s| yes(s)) { r.book.insert("is_desiderata".into(), json!(1)); }
    if let Some(n) = get("durata_minuti").and_then(|s| s.parse::<i64>().ok()).filter(|n| (1..10_000).contains(n)) { r.book.insert("durata_minuti".into(), json!(n)); }
    if let Some(n) = get("rating").and_then(catalog::half) { r.book.insert("rating".into(), json!(n)); }
    // a number without its unit is a page
    if let Some(n) = get("pagina_corrente").and_then(|s| s.parse::<i64>().ok()).filter(|n| *n > 0) {
        let unit = get("avanzamento_in").filter(|u| ["percento", "minuti"].contains(u)).unwrap_or("pagine");
        if unit != "percento" || n <= 100 { r.book.insert("pagina_corrente".into(), json!(n)); r.book.insert("avanzamento_in".into(), json!(unit)); }
    }
    for k in ["date_read", "date_started", "data_acquisizione"] { if let Some(d) = get(k).and_then(date) { r.book.insert(k.into(), json!(d)); } }
    if let Some(s) = get("stato_lettura").and_then(reading).or(r.book.contains_key("date_read").then_some("letto")) { r.book.insert("stato_lettura".into(), json!(s)); }
    for k in ["preferito", "firmata", "non_prestare", "non_pubblicare"] { if get(k).is_some_and(yes) { r.book.insert(k.into(), json!(1)); } }
    if let Some(p) = catalog::price(get("value").unwrap_or("")).ok().flatten() { r.book.insert("value".into(), json!(p)); }
    let place = ["stanza", "scaffale", "mensola"].map(|k| text::collapse(get(k).unwrap_or("")));
    if place.iter().any(|s| !s.is_empty()) { r.shelf = Some(place); }
    for k in ["primary_author", "secondary_author", "autori"] { r.authors.extend(people(get(k).unwrap_or(""))); }
    for (role, col, _) in ROLES { r.roles.insert(role, people(get(col).unwrap_or(""))); }
    r.publishers = get("editore").unwrap_or("").split(';').map(text::collapse).filter(|s| !s.is_empty()).collect();
    r.genre = get("genere").map(String::from);
    Ok(r)
}
fn people(cell: &str) -> Vec<String> { crate::names::split(cell) }

/// The sites where people keep what they have read, each with its own words for the same columns.
#[derive(Clone, Copy)]
enum Shelf { Goodreads, StoryGraph }
impl Shelf {
    fn of(head: &[String]) -> Option<Shelf> {
        let has = |k: &str| head.iter().any(|h| text::trim(h).eq_ignore_ascii_case(k));
        if has("Title") && has("Exclusive Shelf") { Some(Shelf::Goodreads) }
        else if has("Title") && has("Read Status") && has("Star Rating") { Some(Shelf::StoryGraph) }
        else { None }
    }
    /// A column that is not listed is left out: "Average Rating" is everybody's, not one's own.
    fn header(self, h: &str) -> String {
        let h = text::trim(h).to_lowercase();
        match (self, h.as_str()) {
            (_, "title") => "titolo",
            (Shelf::Goodreads, "author") | (Shelf::StoryGraph, "authors") => "autori",
            (Shelf::Goodreads, "additional authors") => "co_autori",
            (Shelf::Goodreads, "isbn") => "isbn10",
            (Shelf::Goodreads, "isbn13") | (Shelf::StoryGraph, "isbn/uid") => "isbn13",
            (Shelf::Goodreads, "my rating") | (Shelf::StoryGraph, "star rating") => "rating",
            (Shelf::Goodreads, "publisher") => "editore",
            (Shelf::Goodreads, "binding") | (Shelf::StoryGraph, "format") => "formato",
            (Shelf::Goodreads, "number of pages") => "numero_pagine",
            (Shelf::Goodreads, "year published") => "anno_pubblicazione",
            (Shelf::Goodreads, "original publication year") => "_anno_prima",
            (Shelf::Goodreads, "date read") | (Shelf::StoryGraph, "last date read") => "date_read",
            (Shelf::Goodreads, "bookshelves") | (Shelf::StoryGraph, "tags") => "parole_chiave",
            (Shelf::Goodreads, "exclusive shelf") | (Shelf::StoryGraph, "read status") => "stato_lettura",
            (Shelf::Goodreads, "my review") | (Shelf::StoryGraph, "review") => "review",
            (Shelf::Goodreads, "private notes") => "private_comment",
            (Shelf::Goodreads, "owned copies") => "copie_totali",
            _ => return format!("_{h}"),
        }.into()
    }
}

/// The habits of those files: codes written as formulas, the series inside the title, reviews in HTML.
fn from_shelf(c: &mut Cells) {
    for k in ["isbn10", "isbn13"] {
        if let Some(v) = c.get_mut(k) { *v = v.trim().trim_start_matches('=').trim_matches('"').into(); }
    }
    if let Some(m) = c.get("titolo").and_then(|t| re!(r"^(.+?)\s*\(([^()]+?),?\s*#(\d+(?:\.\d+)?)\)$").captures(t.trim())).map(|m| [m[1].to_string(), m[2].to_string(), m[3].to_string()]) {
        let [t, s, n] = m;
        for (k, v) in [("titolo", t), ("collana", s), ("numero_serie", n)] { c.insert(k.into(), v); }
    }
    for k in ["review", "private_comment"] {
        if let Some(v) = c.get_mut(k) { *v = text::html_to_plain(v); }
    }
    // names in a row are parted by commas there, by semicolons here
    for k in ["autori", "co_autori"] { if let Some(v) = c.get_mut(k) { *v = v.replace(", ", "; "); } }
    let first = c.remove("_anno_prima").unwrap_or_default();
    let year = c.entry("anno_pubblicazione".into()).or_default();
    if year.trim().is_empty() { *year = first; }
    let own = ["read", "currently-reading", "to-read", "did-not-finish"];
    if let Some(v) = c.get_mut("parole_chiave") { *v = v.split(',').map(str::trim).filter(|t| !t.is_empty() && !own.contains(t)).collect::<Vec<_>>().join(", "); }
}

/// Repairs the accents LibraryThing exports are known to break.
fn repair(s: &str) -> String {
    [("©♭", "é"), ("©¨", "è"), ("©†", "à"), ("Ã©", "é"), ("Ã¨", "è"), ("Ã ", "à"), ("Ã¹", "ù"), ("Ã²", "ò"), ("Ã¬", "ì")].iter().fold(s.to_string(), |s, (a, b)| s.replace(a, b))
}

pub(crate) fn date(s: &str) -> Option<String> {
    let s = text::trim(s);
    ["%Y-%m-%d", "%Y/%m/%d", "%d/%m/%Y", "%b %d, %Y", "%B %d, %Y", "%d %b %Y", "%d %B %Y"].iter()
        .find_map(|f| chrono::NaiveDate::parse_from_str(s, f).ok())
        .or_else(|| re!(r"^(\d{4}-\d{1,2}-\d{1,2})").captures(s).and_then(|m| chrono::NaiveDate::parse_from_str(&m[1], "%Y-%m-%d").ok()))
        .map(|d| d.format("%Y-%m-%d").to_string())
}

pub fn is_librarything(h: &[String]) -> bool {
    let l: Vec<String> = h.iter().map(|x| text::trim(x).to_lowercase()).collect();
    ["book id", "title", "isbns", "primary author"].iter().all(|k| l.iter().any(|x| x == k))
}

/// LibraryThing columns this app keeps but does not edit.
const EXTRA: [(&str, &str); 13] = [
    ("Comment", "comment"), ("Physical Description", "physical_description"), ("LCCN", "lccn"), ("LC Classification", "lc_classification"),
    ("Other Call Number", "other_call_number"), ("Entry Date", "entry_date"), ("BCID", "bcid"), ("OCLC", "oclc"), ("Work id", "work_id"),
    ("Source", "source"), ("Dewey Wording", "dewey_wording"), ("Sort Character", "sort_character"), ("Primary Author Role", "primary_author_role"),
];

pub fn librarything_row(c: &Cells, has_series: bool) -> Res<Row> {
    let c: Cells = c.iter().map(|(k, v)| (k.trim().to_lowercase(), text::trim(unescape_formula(&repair(v))).to_string())).collect();
    let get = |k: &str| c.get(&k.to_lowercase()).map(|s| s.as_str()).filter(|s| !s.is_empty());
    let mut r = Row { external: get("Book Id").and_then(|s| s.parse().ok()), ..Default::default() };
    let mut set = |k: &str, v: Value| { if !v.is_null() { r.book.insert(k.into(), v); } };
    for (h, k) in [("Title", "titolo"), ("Tags", "parole_chiave"), ("Review", "review"), ("Private Comment", "private_comment"), ("From Where", "from_where"), ("Condition", "condition_lt"), ("Summary", "descrizione")] {
        set(k, json!(get(h)));
    }
    if let Some(d) = get("Date").filter(|d| *d != "0") {
        set("anno_pubblicazione", json!(re!(r"-?\d{1,4}").find(d).and_then(|m| m.as_str().parse::<i64>().ok())));
    }
    for i in get("ISBNs").or(get("ISBN")).unwrap_or("").trim_matches(['[', ']']).split([',', ' ']).filter_map(isbn::typed) {
        set(if i.len() == 13 { "isbn13" } else { "isbn10" }, json!(i));
    }
    set("ean", json!(get("Barcode").and_then(isbn::normalize_ean)));
    set("lingua", json!(get("Languages").map(lang::normalize)));
    set("original_languages", json!(get("Original Languages").map(lang::normalize)));
    let digits = |h: &str| get(h).and_then(|s| re!(r"\d+").find(s).and_then(|m| m.as_str().parse::<i64>().ok())).filter(|n| *n > 0);
    set("numero_pagine", json!(digits("Page Count")));
    set("copie_totali", json!(digits("Copies").map(|n| n.min(2000))));
    if let Some(m) = get("Media") {
        // Pinakes writes "Libro cartaceo" for everything on paper: that names no format of its own.
        if m != "Libro cartaceo" { set("formato", json!(m)); }
        set("tipo_media", json!(media::infer(m)));
    }
    // A code this app cannot read must not lose the whole book.
    set("classificazione_dewey", json!(get("Dewey Decimal").filter(|d| crate::dewey::is_valid(d))));
    set("prezzo", json!(get("List Price").or(get("Purchase Price")).and_then(|p| catalog::price(p).ok().flatten())));
    set("value", json!(get("Value").and_then(|p| catalog::price(p).ok().flatten())));
    set("rating", json!(get("Rating").and_then(catalog::half)));
    set("peso", json!(get("Weight").and_then(|w| re!(r"\d+(?:[.,]\d+)?").find(w).and_then(|m| m.as_str().replace(',', ".").parse::<f64>().ok()))));
    let round = |s: &str| re!(r"\d+\.\d+").replace_all(s, |m: &regex::Captures| format!("{}", (m[0].parse::<f64>().unwrap_or(0.0) * 100.0).round() / 100.0)).into_owned();
    let dim: Vec<String> = [("Height", "H"), ("Thickness", "T"), ("Length", "L")].iter().filter_map(|(h, l)| get(h).map(|v| format!("{l}: {}", round(v)))).collect();
    set("dimensioni", if dim.is_empty() { json!(get("Dimensions")) } else { json!(dim.join(" × ")) });
    for (h, k) in [("Acquired", "data_acquisizione"), ("Date Started", "date_started"), ("Date Read", "date_read")] { set(k, json!(get(h).and_then(date))); }
    set("issn", json!(get("ISSN").map(|s| s.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()).filter(|s| re!(r"\A\d{7}[\dX]\z").is_match(s))));
    // LibraryThing's own shelves say what the book is to its reader.
    let shelves: Vec<String> = get("Collections").unwrap_or("").split(',').map(|s| text::trim(s).to_lowercase()).collect();
    let on = |n: &str| shelves.iter().any(|s| s == n);
    if on("wishlist") { set("is_desiderata", json!(1)); }
    let state = if get("Date Read").and_then(date).is_some() || on("read but unowned") { Some("letto") } else if get("Date Started").and_then(date).is_some() || on("currently reading") { Some("in_lettura") } else if on("to read") { Some("da_leggere") } else { None };
    set("stato_lettura", json!(state));
    // "Name ; 14" or "Name (3)". Pinakes puts the series under Collections when it has no Series column.
    let own = ["your library", "wishlist", "currently reading", "to read", "read but unowned", "favorites"];
    let series = get("Series").or_else(|| get("Collections").filter(|s| !has_series && !s.split(',').any(|x| own.contains(&text::trim(x).to_lowercase().as_str()))));
    if on("favorites") { set("preferito", json!(1)); }
    if let Some(s) = series {
        match re!(r"^(.+?)\s*(?:;\s*(\d+)|\((\d+)\))\s*$").captures(s) {
            Some(m) => { set("collana", json!(m[1].trim())); set("numero_serie", json!(m.get(2).or(m.get(3)).map(|x| x.as_str()))); }
            None => set("collana", json!(s)),
        }
    }
    let extra: Map<String, Value> = EXTRA.iter().filter_map(|(h, k)| get(h).map(|v| (k.to_string(), json!(v)))).collect();
    if !extra.is_empty() { set("extra", Value::Object(extra)); }

    r.authors.extend(get("Primary Author").map(String::from));
    let roles: Vec<String> = get("Secondary Author Roles").unwrap_or("").split(';').map(|s| text::trim(s).to_lowercase()).collect();
    for (n, a) in get("Secondary Author").unwrap_or("").split(';').map(text::collapse).filter(|s| !s.is_empty()).enumerate() {
        let x = roles.get(n).map(|s| s.as_str()).unwrap_or("");
        let has = |w: &[&str]| w.iter().any(|w| x.contains(w));
        let role = if has(&["co-author", "coauthor", "co-autore"]) { "co-autore" } else if has(&["translator", "traduttore"]) { "traduttore" } else if has(&["illustrator", "illustratore"]) { "illustratore" } else if has(&["colorist", "colourist"]) { "colorista" } else if has(&["editor", "curator"]) { "curatore" } else if has(&["scriptwriter"]) { "sceneggiatore" } else if has(&["penciller", "penciler"]) { "disegnatore" } else if has(&["inker"]) { "inchiostratore" } else if has(&["letterer"]) { "letterista" } else {
            if !r.authors.contains(&a) { r.authors.push(a) }
            continue;
        };
        r.roles.entry(role).or_default().push(a);
    }
    if let Some(p) = get("Publication") {
        let n = re!(r",\s*([^,]+),\s*\d{4}").captures(p).or_else(|| re!(r"^([^(]+?)\s*\(\d{4}\)").captures(p)).or_else(|| re!(r"^([^,]+),\s*\d{4}$").captures(p)).map(|m| m[1].to_string()).unwrap_or(p.into());
        r.publishers.push(text::collapse(&n));
    }
    r.genre = get("Subjects").map(|s| text::collapse(s.split(',').next().unwrap())).filter(|s| !s.is_empty());
    // a book still out has the day it is due where a returned one has the day it came back
    let out = get("Lending Status").is_some_and(|s| s.eq_ignore_ascii_case("checked out"));
    let end = get("Lending End").and_then(date);
    r.loan = get("Lending Patron").filter(|p| !p.eq_ignore_ascii_case("(no name)")).map(|p| Loan { who: p.into(), from: get("Lending Start").and_then(date), due: end.clone().filter(|_| out), back: end.filter(|_| !out) });
    Ok(r)
}

/// The catalogue book a row refers to. A number alone never decides: another program's
/// numbering only counts when the title agrees too.
pub fn find(c: &Connection, r: &Row) -> Res<Option<i64>> {
    let s = |k: &str| r.book.get(k).and_then(|v| v.as_str());
    let title = text::collapse(s("titolo").unwrap_or("")).to_lowercase();
    let mut hits: Vec<i64> = vec![];
    for k in ["isbn13", "isbn10", "ean"] {
        let Some(v) = s(k) else { continue };
        let (a, b) = isbn::variants(v);
        // the same edition can carry its ISBN in the barcode field
        let mut st = c.prepare_cached("SELECT id FROM libri WHERE (isbn13 IN (?1, ?3) OR isbn10 IN (?1, ?2) OR ean IN (?1, ?3)) AND deleted_at IS NULL ORDER BY isbn13 IS NULL, id")?;
        for i in st.query_map(params![v, a, b], |r| r.get::<_, i64>(0))? {
            let i = i?;
            if !hits.contains(&i) { hits.push(i) }
        }
    }
    if hits.len() > 1 { return Err(Error::new(409, "I codici di questa riga appartengono a libri diversi.")); }
    if let Some(i) = hits.first() { return Ok(Some(*i)); }
    let clash = |o: &Value| ["isbn13", "isbn10", "ean"].iter().any(|k| matches!((s(k), o[*k].as_str()), (Some(x), Some(y)) if x != y));
    // the same number and title by two different people are two books
    let stranger = |o: &Value| { let a = by_role(o, "principale"); !a.is_empty() && !r.authors.is_empty() && !r.authors.iter().any(|x| a.iter().any(|y| crate::names::same(x, y))) };
    for i in [r.id, r.external].into_iter().flatten() {
        if let Ok(o) = catalog::get(c, i) {
            if text::collapse(o["titolo"].as_str().unwrap_or("")).to_lowercase() == title && !clash(&o) && !stranger(&o) { return Ok(Some(i)); }
        }
    }
    if let Some(first) = r.authors.first().filter(|_| !title.is_empty()) {
        let key = catalog::author_key(&names::unquoted(first));
        let exact = crate::search::quoted_value(first).map(|_| names::unquoted(first));
        let mut st = c.prepare_cached("SELECT DISTINCT l.id, a.nome FROM libri l JOIN libri_autori la ON la.libro_id = l.id JOIN autori a ON a.id = la.autore_id WHERE a.chiave = ? AND l.deleted_at IS NULL")?;
        let ids: Vec<i64> = st.query_map([key], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|(_, n)| exact.as_ref().is_none_or(|e| e.to_lowercase() == n.to_lowercase())).map(|x| x.0).collect();
        for i in ids {
            let o = catalog::get_any(c, i)?;
            if text::collapse(o["titolo"].as_str().unwrap_or("")).to_lowercase() == title && !clash(&o) { return Ok(Some(i)); }
        }
    } else if !title.is_empty() && r.id.is_none() && r.external.is_none() {
        // a title and nothing else is the same as another title and nothing else: a file read twice adds nothing
        let mut st = c.prepare_cached("SELECT id FROM libri l WHERE titolo = ? COLLATE NOCASE AND deleted_at IS NULL AND NOT EXISTS (SELECT 1 FROM libri_autori WHERE libro_id = l.id)")?;
        let ids: Vec<i64> = st.query_map([text::collapse(s("titolo").unwrap_or(""))], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for i in ids {
            if !clash(&catalog::get_any(c, i)?) { return Ok(Some(i)); }
        }
    }
    Ok(None)
}

pub(crate) fn genre(c: &Connection, name: &str) -> Res<i64> {
    let n = text::collapse(name).to_lowercase();
    if let Some(id) = c.prepare_cached("SELECT id FROM generi WHERE nome = ? ORDER BY parent_id IS NOT NULL, id LIMIT 1")?.query_row([text::collapse(name)], |r| r.get(0)).optional()? { return Ok(id); }
    let all = catalog::rows(c, "SELECT id, nome FROM generi ORDER BY parent_id IS NOT NULL, id", &[])?;
    if let Some(g) = all.iter().find(|g| g["nome"].as_str().unwrap_or("").to_lowercase() == n) { return Ok(g["id"].as_i64().unwrap()); }
    catalog::entity_save(c, "genres", None, &json!({ "nome": name }))
}

/// Writes one row. An empty cell never erases what the library already knows.
fn apply(c: &Connection, r: &Row, existing: Option<i64>, fam: &Families) -> Res<i64> {
    let mut b = r.book.clone();
    let old = existing.map(|i| catalog::get(c, i)).transpose()?;
    if let Some(o) = &old {
        // copies, wish list and media type of a book already here belong to its owner
        b.retain(|k, _| fam.allows(k));
        for k in ["copie_totali", "is_desiderata", "tipo_media"] { b.remove(k); }
        for k in ["isbn10", "isbn13", "ean"] {
            if o[k].is_string() { b.remove(k); }
        }
        if o["stato_lettura"] != "da_leggere" { b.remove("stato_lettura"); }
    }
    if let Some(d) = b.get("classificazione_dewey").and_then(|d| d.as_str()) {
        if !crate::dewey::is_valid(d) { b.remove("classificazione_dewey"); }
    }
    let extra = b.remove("extra");
    if !r.own.is_empty() && fam.allows("campi") { b.insert("campi".into(), Value::Object(r.own.clone())); }
    let may = |k: &str| old.is_none() || fam.allows(k);
    if let Some(g) = r.genre.as_ref().filter(|_| may("genere_id")) { b.insert("genere_id".into(), json!(genre(c, g)?)); }
    if let Some(s) = r.shelf.as_ref().filter(|_| may("posizione_id")) { b.insert("posizione_id".into(), json!(crate::places::find(c, s)?)); }
    if !r.publishers.is_empty() && may("editori") {
        // one name corrects the main publisher and leaves the others in place
        let mut p: Vec<Value> = r.publishers.iter().map(|p| json!(p)).collect();
        if p.len() == 1 { p.extend(old.iter().flat_map(|o| o["editori"].as_array().unwrap().iter().skip(1).map(|e| e["id"].clone()))); }
        b.insert("editori".into(), json!(p));
    }
    let mut a: Vec<Value> = vec![];
    for (role, new) in std::iter::once(("principale", &r.authors)).chain(ROLES.iter().filter_map(|(k, _, _)| r.roles.get(k).map(|v| (*k, v)))) {
        if new.is_empty() || !may(role) {
            a.extend(old.iter().flat_map(|o| o["autori"].as_array().unwrap().iter().filter(|x| x["ruolo"] == role).map(|x| json!({ "id": x["id"], "ruolo": role }))));
        } else {
            a.extend(new.iter().map(|n| json!({ "nome": n, "ruolo": role })));
        }
    }
    // roles the file has no column for
    if let Some(o) = &old {
        for x in o["autori"].as_array().unwrap() {
            let k = x["ruolo"].as_str().unwrap();
            if k != "principale" && !r.roles.contains_key(k) { a.push(json!({ "id": x["id"], "ruolo": k })); }
        }
    }
    b.insert("autori".into(), json!(a));
    let id = catalog::save(c, existing, &Value::Object(b))?;
    // the tags of the file are added: the ones put here by hand stay
    if fam.allows("tag") { tags::put(c, id, &json!(r.tags))?; }
    if let Some(Value::Object(x)) = extra {
        let mut all = old.as_ref().and_then(|o| o["extra"].as_object().cloned()).unwrap_or_default();
        all.extend(x);
        c.execute("UPDATE main.libri SET extra = ? WHERE id = ?", params![Value::Object(all).to_string(), id])?;
    }
    if let Some(Loan { who, from, due, back }) = &r.loan {
        let same: i64 = c.query_row("SELECT count(*) FROM prestiti x LEFT JOIN persone pe ON pe.id = x.persona_id WHERE x.libro_id = ?1 AND (lower(x.persona) = lower(?2) OR pe.chiave = ?5) AND (?3 IS NULL OR x.data_prestito = ?4)", params![id, who, from, from, crate::people::key(who)], |r| r.get(0))?;
        if same == 0 && r.book.get("is_desiderata").is_none() {
            let start = from.clone().or(back.clone()).unwrap_or_else(catalog::today);
            let l = catalog::lend(c, &json!({ "libro_id": id, "persona": who, "data_prestito": start, "data_scadenza": due.as_ref().filter(|d| **d >= start) }))?;
            if let Some(t) = back.as_ref().filter(|t| **t >= start) { catalog::give_back(c, l, &json!({ "data": t }))?; }
        }
    }
    Ok(id)
}

pub(crate) type Line = (u64, Option<Vec<String>>);
/// The names of the columns, and the rows with their number in the file.
pub(crate) type Table = (Vec<String>, Vec<Line>);
/// Whether a word is the name this program gives to a column it reads.
pub fn field(k: &str) -> bool { known(k) && header(k) == k }

fn named(r: &[String]) -> bool {
    is_librarything(r) || r.iter().any(|h| ["titolo", "isbn13", "isbn10", "ean"].contains(&header(h).as_str()))
}
/// A list without titles over its columns is still a list when one column is made of ISBNs.
fn codes_only(rows: &[Line]) -> Option<Vec<String>> {
    let first: Vec<&Vec<String>> = rows.iter().filter_map(|r| r.1.as_ref()).filter(|r| r.iter().any(|x| !x.trim().is_empty())).take(20).collect();
    let wide = first.iter().map(|r| r.len()).max()?;
    let col = (0..wide).find(|i| first.iter().filter(|r| r.get(*i).is_some_and(|v| isbn::typed(v).is_some())).count() * 2 > first.len())?;
    Some((0..wide).map(|i| if i == col { "isbn13".into() } else { format!("_{i}") }).collect())
}

/// Excel and OpenDocument: the first sheet that looks like a list, wherever its header is.
fn workbook(bytes: &[u8], named: &dyn Fn(&[String]) -> bool) -> Res<Table> {
    use calamine::{Data, Reader};
    let bad = |_| Error::new(422, "Il foglio di calcolo non si apre: salvalo di nuovo come .xlsx o CSV.");
    let mut w = calamine::open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(bad)?;
    let mut plain = None;
    for name in w.sheet_names() {
        let Ok(r) = w.worksheet_range(&name) else { continue };
        let top = r.start().map(|s| s.0 as u64).unwrap_or(0) + 1;
        let rows: Vec<Line> = r.rows().enumerate().map(|(n, r)| (top + n as u64, Some(r.iter().map(|c| match c {
            // 9788807900389 is stored as a decimal number
            Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
            Data::DateTime(d) if d.is_datetime() => { let (y, m, d, ..) = d.to_ymd_hms_milli(); format!("{y:04}-{m:02}-{d:02}") }
            Data::Bool(b) => (if *b { "1" } else { "0" }).into(),
            Data::Error(_) | Data::Empty => String::new(),
            c => c.to_string(),
        }).collect()))).collect();
        if let Some(i) = rows.iter().take(15).position(|r| named(r.1.as_ref().unwrap())) {
            let head = rows[i].1.clone().unwrap();
            return Ok((head, rows.into_iter().skip(i + 1).collect()));
        }
        if plain.is_none() { plain = codes_only(&rows).map(|h| (h, rows)); }
    }
    plain.ok_or_else(|| Error::new(422, "Nel file manca la colonna del titolo o dell'ISBN."))
}

fn table(bytes: &[u8]) -> Res<Table> { table_with(bytes, &named) }
/// `named` says whether a row is the one with the names of the columns.
fn table_with(bytes: &[u8], named: &dyn Fn(&[String]) -> bool) -> Res<Table> {
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) { return workbook(bytes, named); }
    let src = decode(bytes);
    // one column has no separator to recognise: it must at least be a list of codes or titles
    let d = delimiter(&src);
    let mut rd = csv::ReaderBuilder::new().delimiter(d.unwrap_or(b'\t')).has_headers(false).flexible(true).from_reader(src.as_bytes());
    let mut rows: Vec<Line> = rd.records().enumerate().map(|(n, r)| match r {
        Ok(r) => (r.position().map(|p| p.line()).unwrap_or(n as u64 + 1), Some(r.iter().map(String::from).collect())),
        Err(e) => (e.position().map(|p| p.line()).unwrap_or(n as u64 + 1), None),
    }).collect();
    let head = rows.first().and_then(|r| r.1.clone()).unwrap_or_default();
    if !named(&head) {
        if let Some(h) = codes_only(&rows) { return Ok((h, rows)); }
        return Err(Error::new(422, if d.is_none() { "Il file non è un CSV o TSV riconoscibile." } else { "Nel file manca la colonna del titolo o dell'ISBN." }));
    }
    rows.remove(0);
    Ok((head, rows))
}

/// Reads a spreadsheet, a CSV or a TSV. With `run` false nothing is kept: the same code runs and is
/// rolled back, so the preview says exactly what the import will do.
pub fn import(c: &Connection, bytes: &[u8], fam: &Families, run: bool) -> Res<Value> { import_as(c, bytes, fam, run, "") }
/// The same, for the columns of another program: `way` is the extension that says what they are.
pub fn import_as(c: &Connection, bytes: &[u8], fam: &Families, run: bool, way: &str) -> Res<Value> {
    let (raw, lines) = if way.is_empty() { table(bytes)? } else {
        let w = crate::extensions::way(c, way)?;
        crate::extensions::turn(&w, table_with(bytes, &|h| crate::extensions::reads(&w, h))?)?
    };
    let raw: Vec<String> = raw.iter().map(|s| unescape_formula(s.trim()).to_string()).collect();
    let lt = is_librarything(&raw);
    let has_series = raw.iter().any(|h| h.eq_ignore_ascii_case("series"));
    let shelf = Shelf::of(&raw);
    let head: Vec<String> = raw.iter().map(|h| if lt { h.clone() } else if let Some(s) = shelf { s.header(h) } else { header(h) }).collect();
    // a column with the name of a field made at home fills it
    let mine: Vec<(usize, i64)> = raw.iter().enumerate().map(|(n, h)| Ok(fields::called(c, h)?.map(|i| (n, i)))).collect::<Res<Vec<_>>>()?.into_iter().flatten().collect();
    let mut strange = std::collections::BTreeSet::new();
    let (mut wrong, mut nameless) = (vec![], 0);
    let tx = c.unchecked_transaction()?;
    let (mut new, mut upd, mut skip, mut ids, mut errors, mut sample) = (0, 0, 0, vec![], vec![], vec![]);
    let mut changes: std::collections::BTreeMap<&str, i64> = Default::default();
    for (line, rc) in lines {
        let mut title = String::new();
        c.execute_batch("SAVEPOINT riga")?;
        let res = (|| -> Res<()> {
            let rc = rc.ok_or_else(|| Error::new(422, "Riga illeggibile."))?;
            if rc.iter().all(|x| x.trim().is_empty()) { return Ok(()); }
            let mut cells = Cells::new();
            for (h, v) in head.iter().zip(rc.iter()) {
                // two columns with the same meaning: the first that says something wins
                let e = cells.entry(h.clone()).or_default();
                if e.trim().is_empty() { *e = if ["descrizione", "Summary"].contains(&h.as_str()) { v.to_string() } else { text::decode_entities(v) }; }
            }
            if shelf.is_some() { from_shelf(&mut cells); }
            title = cells.get("titolo").or(cells.get("Title")).map(|t| text::collapse(t)).unwrap_or_default();
            let mut row = if lt { librarything_row(&cells, has_series)? } else { csv_row(&cells)? };
            for (n, i) in &mine {
                if let Some(v) = rc.get(*n).map(|v| text::trim(unescape_formula(v))).filter(|v| !v.is_empty()) { row.own.insert(i.to_string(), json!(v)); }
            }
            if let Some(k) = row.kind.as_deref() {
                match types::find(c, k)? { Some(t) => { row.book.insert("tipo_media".into(), json!(t)); } None if strange.len() < 50 => { strange.insert(k.to_string()); } None => {} }
            }
            title = row.book.get("titolo").and_then(|t| t.as_str()).unwrap_or("").into();
            let hit = find(c, &row)?;
            let coded = |r: &Row| ["isbn13", "isbn10", "ean"].iter().find_map(|k| r.book.get(*k).and_then(|v| v.as_str()).map(String::from));
            if title.is_empty() && hit.is_none() {
                // the code stands in for the title until the catalogues give the real one
                title = coded(&row).ok_or_else(|| Error::new(422, "Titolo mancante"))?;
                row.book.insert("titolo".into(), json!(title));
                nameless += 1;
            }
            if let Some(v) = ["isbn13", "isbn10"].iter().filter_map(|k| cells.get(*k)).find(|v| !v.trim().is_empty() && v.trim() != "0").filter(|_| !lt && coded(&row).is_none()) {
                wrong.push(json!({ "riga": line, "titolo": title, "valore": v }));
            }
            if hit.is_some() && !fam.update() { skip += 1; return Ok(()); }
            let whole = |i: i64| -> Res<Value> { let mut v = catalog::get_any(c, i)?; v["tag"] = json!(tags::of(c, i)?); v["campi"] = fields::of(c, i)?; Ok(v) };
            let was = hit.filter(|_| !run).map(whole).transpose()?;
            // an item that was already here has a history: the row of the file is one more line of it
            let id = match hit { Some(i) => crate::story::around(c, i, || apply(c, &row, hit, fam))?, None => apply(c, &row, hit, fam)? };
            if let Some(w) = was { for f in differing(&w, &whole(id)?) { *changes.entry(f).or_default() += 1; } }
            if sample.len() < 30 {
                let b = catalog::get_any(c, id)?;
                sample.push(json!({ "titolo": b["titolo"], "autore": b["autori"][0]["nome"], "editore": b["editori"][0]["nome"], "anno": b["anno_pubblicazione"], "isbn": b["isbn13"], "nuovo": hit.is_none() }));
            }
            if hit.is_some() { upd += 1 } else { new += 1 }
            ids.push(id);
            Ok(())
        })();
        if let Err(e) = res {
            c.execute_batch("ROLLBACK TO riga")?;
            errors.push(json!({ "riga": line, "titolo": title, "errore": e.msg, "campo": e.data["field"] }));
        }
        c.execute_batch("RELEASE riga")?;
    }
    if run { tx.commit()? } else { tx.rollback()?; ids.clear() }
    Ok(json!({ "formato": if lt { "librarything" } else { "csv" }, "nuovi": new, "aggiornati": upd, "saltati": skip, "senza_titolo": nameless, "isbn_errati": wrong, "tipi_ignoti": strange, "errori": errors, "ids": ids, "cambi": changes, "anteprima": sample }))
}

// ---- out -------------------------------------------------------------------

pub(crate) fn write(delim: u8, head: &[&str], rows: Vec<Vec<String>>) -> Res<Vec<u8>> {
    let mut w = csv::WriterBuilder::new().delimiter(delim).terminator(csv::Terminator::Any(b'\n')).from_writer(b"\xef\xbb\xbf".to_vec());
    let io = |e: csv::Error| Error::new(500, "Errore di lettura o scrittura su disco.").with(json!(e.to_string()));
    // the name of a field made at home is as free as what is in it
    w.write_record(head.iter().map(|c| escape_formula(c))).map_err(io)?;
    for r in rows { w.write_record(r.iter().map(|c| escape_formula(c))).map_err(io)?; }
    w.into_inner().map_err(|e| Error::new(500, "Errore di lettura o scrittura su disco.").with(json!(e.to_string())))
}
fn cell(v: &Value) -> String {
    match v { Value::Null => String::new(), Value::String(s) => s.clone(), v => v.to_string() }
}
fn by_role<'a>(b: &'a Value, role: &str) -> Vec<&'a str> {
    b["autori"].as_array().into_iter().flatten().filter(|a| a["ruolo"] == role).filter_map(|a| a["nome"].as_str()).collect()
}

pub fn export(app: &App, c: &Connection, r: &Req) -> Res<Reply> {
    if r.q("formato") == "web" { return web_bundle(app, c, r); }
    if r.q("formato") == "modello" {
        let head = ["titolo", "autori", "isbn13", "editore", "anno_pubblicazione", "tipo_media", "genere", "stanza", "scaffale", "mensola", "stato_lettura", "rating", "private_comment", "is_desiderata"];
        let row = ["Il nome della rosa", "Umberto Eco", "", "", "", "libro", "", "Soggiorno", "Libreria grande", "3", "letto", "5", "", ""].map(String::from).to_vec();
        return Ok(Reply::File { name: "pinakes-modello.csv".into(), mime: "text/csv; charset=utf-8".into(), bytes: write(b';', &head, vec![row])? });
    }
    let lt = r.q("formato") == "librarything";
    let list = catalog::list(c, r, true)?;
    // Pinakes knows wanted books only with its wish-list plugin: without it they would arrive as
    // owned, so they travel only when asked for.
    let wanted = r.q("desiderata") == "1" || r.q("con_desiderata") == "1";
    let wanted = wanted || r.q("formato") == "completo";
    let books: Vec<&Value> = list["items"].as_array().unwrap().iter().filter(|b| wanted || b["is_desiderata"] != 1).collect();
    let day = catalog::today();
    if lt {
        let mut rows = vec![];
        for b in books { rows.push(lt_out(c, b)?); }
        return Ok(Reply::File { name: format!("librarything_{day}.tsv"), mime: "text/tab-separated-values; charset=utf-8".into(), bytes: write(b'\t', &LT_HEAD, rows)? });
    }
    let mut head = vec!["id", "isbn10", "isbn13", "ean", "titolo", "sottotitolo", "descrizione", "autori", "co_autori", "editore", "anno_pubblicazione", "lingua", "edizione", "numero_pagine", "genere", "formato", "tipo_media", "prezzo", "copie_totali", "collana", "numero_serie", "traduttore", "illustratore", "curatore", "colorista", "classificazione_dewey", "parole_chiave"];
    let full = r.q("formato") == "completo";
    let wanted = wanted || full;
    if wanted { head.push("is_desiderata"); }
    if full { head.extend(["luogo_pubblicazione", "tipo_supporto", "numero_catalogo", "paese", "durata_minuti", "interpreti", "tracce", "stanza", "scaffale", "mensola", "stato_lettura", "rating", "date_read", "review", "private_comment", "preferito", "data_acquisizione", "from_where", "date_started", "pagina_corrente", "avanzamento_in", "condition_lt", "value", "proprietario", "firmata", "dedica", "non_prestare", "non_pubblicare", "sceneggiatore", "disegnatore", "inchiostratore", "letterista", "piattaforma", "giocatori", "personaggi", "arco", "classificazione_eta", "tag", "raccolte", "altre_copie"].into_iter().filter(|k| *k != "tipo_supporto").chain(["tipo_acquisizione", "original_languages", "issn", "peso", "dimensioni"]).chain(catalog::DETAILS)); }
    let mut of: std::collections::HashMap<i64, String> = Default::default();
    // a kind made at home has a name that means something elsewhere, not a code
    let kinds: HashMap<String, String> = types::list(c)?.iter().filter(|t| t["di_serie"] == 0).map(|t| (cell(&t["codice"]), cell(&t["nome"]))).collect();
    let own = if full { fields::list(c)? } else { vec![] };
    let names: Vec<&str> = own.iter().filter_map(|f| f["nome"].as_str()).collect();
    if full {
        for x in catalog::rows(c, "SELECT j.libro_id, r.nome FROM raccolte_libri j JOIN raccolte r ON r.id = j.raccolta_id ORDER BY r.ordine, r.id", &[])? {
            let s = of.entry(x["libro_id"].as_i64().unwrap_or(0)).or_default();
            if !s.is_empty() { s.push(';'); }
            s.push_str(x["nome"].as_str().unwrap_or(""));
        }
        // another program knows no rules: a dynamic collection is told by who is in it now
        for (r, name, _) in crate::collections::dynamic(c)? {
            for b in crate::collections::members(c, r)? { let s = of.entry(b).or_default(); if !s.is_empty() { s.push(';'); } s.push_str(&name); }
        }
    }
    let mut rows = vec![];
    for b in books {
        let id = b["id"].as_i64().unwrap_or(0);
        let mut row: Vec<String> = head.iter().map(|k| match *k {
        // numbers of this computer mean nothing in another library
        "id" => String::new(),
        "avanzamento_in" if b["pagina_corrente"].is_null() => String::new(),
        "stanza" | "scaffale" | "mensola" => b["scaffale_"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).map(|p| cell(&p[*k])).unwrap_or_default(),
        "tipo_media" => match b["tipo_media"].as_str().unwrap_or("") {
            t if full => kinds.get(t).cloned().unwrap_or_else(|| t.into()),
            "fumetto" => "libro".into(),
            t if media::WEB.contains(&t) => t.into(),
            _ => "altro".into(),
        },
        "raccolte" => of.get(&b["id"].as_i64().unwrap_or(0)).cloned().unwrap_or_default(),
        // to be read, not to be read back: the number of copies has its own column
        "altre_copie" if b["copie_totali"].as_i64() > Some(1) => others(c, b["id"].as_i64().unwrap_or(0)),
        // the web shows the tracks where a book has its summary
        "descrizione" if !full && b["descrizione"].is_null() => cell(&b["tracce"]),
        k if catalog::DETAILS.contains(&k) => cell(&b["extra"][k]),
        "autori" => by_role(b, "principale").join(";"),
        "editore" => b["editori"].as_array().unwrap().iter().filter_map(|e| e["nome"].as_str()).collect::<Vec<_>>().join(";"),
        k => match ROLES.iter().find(|(_, col, _)| *col == k) {
            Some((role, _, _)) if full => by_role(b, role).join(";"),
            Some((role, _, _)) => { let mut v: Vec<&str> = vec![]; for r in catalog::ROLES.iter().filter(|r| on_web(r) == *role) { for n in by_role(b, r) { if !v.contains(&n) { v.push(n) } } } v.join(";") }
            None => cell(&b[k]),
        },
        }).collect();
        if full {
            if let Some(at) = head.iter().position(|k| *k == "tag") { row[at] = tags::of(c, id)?.iter().map(|t| cell(&t["nome"])).collect::<Vec<_>>().join(";"); }
            let v = fields::of(c, id)?;
            row.extend(own.iter().map(|f| cell(&v[f["id"].to_string()])));
        }
        rows.push(row);
    }
    for h in head.iter_mut().filter(|h| **h == "barcode") { *h = "barcode_etichetta"; }
    head.extend(names);
    Ok(Reply::File { name: format!("pinakes_{day}.csv"), mime: "text/csv; charset=utf-8".into(), bytes: write(b';', &head, rows)? })
}

/// The copies after the first, one after the other: number, code, state and place.
fn others(c: &Connection, id: i64) -> String {
    let l = crate::exemplars::list(c, id).unwrap_or_default();
    l.iter().filter(|k| k["prima"] != 1).map(|k| {
        let p = &k["scaffale_"];
        [format!("{}", k["numero"]), cell(&k["etichetta"]), cell(&k["stato"]), cell(&p["stanza"]), cell(&p["scaffale"]), cell(&p["mensola"]), cell(&k["nota"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }).collect::<Vec<_>>().join("; ")
}

/// Pinakes has no single format for everything: its CSV lacks votes, notes and reading dates, the
/// LibraryThing file lacks subtitle and edition and clears them on books already there. So the
/// LibraryThing file goes first and the CSV second.
fn web_bundle(app: &App, c: &Connection, r: &Req) -> Res<Reply> {
    let books = catalog::list(c, r, true)?;
    let books: Vec<&Value> = books["items"].as_array().unwrap().iter().filter(|b| b["is_desiderata"] != 1).collect();
    let mut lt = vec![];
    for b in &books {
        let mut row = lt_out(c, b)?;
        // the number of a book on this computer is another book's number there
        row[0] = String::new();
        // the web keeps whole stars and cuts what is left over: half a star alone would be lost
        if let Some(n) = b["rating"].as_f64() { row[10] = format!("{}", n.floor().max(1.0)); }
        lt.push(row);
    }
    let q = r.query.iter().filter(|(k, _)| *k != "formato").map(|(k, v)| (k.clone(), v.clone())).collect();
    let Reply::File { bytes: csv, .. } = export(app, c, &Req { method: "GET".into(), path: r.path.clone(), query: q, body: vec![] })? else { return Err(Error::new(500, "Operazione non riuscita.")) };
    let note = "1. Import / LibraryThing: 1-librarything.tsv\n2. Import / CSV: 2-libri.csv\n\nIT  Importa prima il file 1 e poi il file 2. L'ordine inverso cancella sottotitolo ed edizione. Se il tuo Pinakes non ha i campi LibraryThing, importa solo il file 2. Se hai già importato questi libri una volta, importa solo il file 2: il file 1 aggiungerebbe di nuovo i libri senza ISBN.\nEN  Import file 1 first, then file 2. The other way round clears subtitle and edition. If your Pinakes does not have the LibraryThing fields, import file 2 only. If you have imported these books before, import file 2 only: file 1 would add the books without an ISBN again.\nFR  Importez d'abord le fichier 1, puis le fichier 2. L'ordre inverse efface le sous-titre et l'édition. Si vous avez déjà importé ces livres, importez seulement le fichier 2 : le fichier 1 ajouterait de nouveau les livres sans ISBN.\nDE  Importiere zuerst Datei 1, dann Datei 2. Die umgekehrte Reihenfolge löscht Untertitel und Ausgabe. Hast du diese Bücher schon einmal importiert, importiere nur Datei 2: Datei 1 würde die Bücher ohne ISBN noch einmal anlegen.\nDA  Importér fil 1 først og derefter fil 2. Den omvendte rækkefølge sletter undertitel og udgave. Har du importeret bøgerne før, så importér kun fil 2: fil 1 ville tilføje bøgerne uden ISBN igen.\n\nPinakes 0.9.9\n";
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let zerr = |e: zip::result::ZipError| Error::new(500, "Errore di lettura o scrittura su disco.").with(json!(e.to_string()));
    let pack = zip::write::SimpleFileOptions::default();
    for (n, b) in [("LEGGIMI.txt", note.as_bytes()), ("1-librarything.tsv", &write(b'\t', &LT_HEAD, lt)?), ("2-libri.csv", &csv)] {
        z.start_file(n, pack).map_err(zerr)?;
        z.write_all(b)?;
    }
    for b in books {
        let (Some(n), Some(i)) = (b["copertina"].as_str(), b["isbn13"].as_str().filter(|i| i.bytes().all(|c| c.is_ascii_digit()))) else { continue };
        if let Some(img) = cover_file(app, n) {
            z.start_file(format!("copertine/{i}.{}", n.rsplit('.').next().unwrap()), pack.compression_method(zip::CompressionMethod::Stored)).map_err(zerr)?;
            z.write_all(&img)?;
        }
    }
    Ok(Reply::File { name: format!("pinakes-web-{}.zip", catalog::today()), mime: "application/zip".into(), bytes: z.finish().map_err(zerr)?.into_inner() })
}

const LT_HEAD: [&str; 55] = ["Book Id", "Title", "Sort Character", "Primary Author", "Primary Author Role", "Secondary Author", "Secondary Author Roles", "Publication", "Date", "Review", "Rating", "Comment", "Private Comment", "Summary", "Media", "Physical Description", "Weight", "Height", "Thickness", "Length", "Dimensions", "Page Count", "LCCN", "Acquired", "Date Started", "Date Read", "Barcode", "BCID", "Tags", "Collections", "Languages", "Original Languages", "LC Classification", "ISBN", "ISBNs", "Subjects", "Dewey Decimal", "Dewey Wording", "Other Call Number", "Copies", "Source", "Entry Date", "From Where", "OCLC", "Work id", "Lending Patron", "Lending Status", "Lending Start", "Lending End", "List Price", "Purchase Price", "Value", "Condition", "ISSN", "Series"];

fn lt_out(c: &Connection, b: &Value) -> Res<Vec<String>> {
    let mut main = by_role(b, "principale").into_iter();
    let first = main.next().unwrap_or("");
    let mut second: Vec<(&str, &str)> = main.map(|n| (n, "")).collect();
    for (role, _, label) in ROLES { second.extend(by_role(b, role).into_iter().map(|n| (n, label))); }
    let loan = catalog::rows(c, "SELECT coalesce(pe.nome, x.persona) AS persona, x.data_prestito FROM prestiti x LEFT JOIN persone pe ON pe.id = x.persona_id WHERE x.libro_id = ? AND x.data_restituzione IS NULL ORDER BY x.id LIMIT 1", &[rusqlite::types::Value::Integer(b["id"].as_i64().unwrap_or(0))])?;
    let loan = loan.first();
    let lang_out = |k: &str| b[k].as_str().unwrap_or("").split(", ").map(lang::english).collect::<Vec<_>>().join(", ");
    Ok(LT_HEAD.iter().map(|h| match *h {
        "Book Id" => cell(&b["id"]),
        "Title" => cell(&b["titolo"]),
        "Primary Author" => first.into(),
        "Secondary Author" => second.iter().map(|x| x.0).collect::<Vec<_>>().join("; "),
        "Secondary Author Roles" => second.iter().map(|x| x.1).collect::<Vec<_>>().join("; "),
        "Publication" => { let p = cell(&b["editori"][0]["nome"]); if p.is_empty() || b["anno_pubblicazione"].is_null() { p } else { format!("{p} ({})", b["anno_pubblicazione"]) } }
        "Date" => cell(&b["anno_pubblicazione"]),
        "Review" => cell(&b["review"]), "Rating" => cell(&b["rating"]), "Private Comment" => cell(&b["private_comment"]), "Summary" => cell(&b["descrizione"]),
        "Media" => { let f = cell(&b["formato"]); if !f.is_empty() { f } else { match b["tipo_media"].as_str() { Some("audiolibro") => "Audiobook", Some("disco") => "CD", Some("dvd") => "DVD", _ => "Libro cartaceo" }.into() } }
        "Weight" => cell(&b["peso"]), "Dimensions" => cell(&b["dimensioni"]), "Page Count" => cell(&b["numero_pagine"]),
        "Acquired" => cell(&b["data_acquisizione"]), "Date Started" => cell(&b["date_started"]), "Date Read" => cell(&b["date_read"]),
        "Barcode" => cell(&b["ean"]), "Tags" => cell(&b["parole_chiave"]),
        "Collections" => {
            let mut s = vec![if b["is_desiderata"] == 1 { "Wishlist" } else { "Your library" }];
            if b["stato_lettura"] == "in_lettura" { s.push("Currently reading") }
            if b["preferito"] == 1 { s.push("Favorites") }
            s.join(", ")
        }
        "Languages" => lang_out("lingua"), "Original Languages" => lang_out("original_languages"),
        "ISBN" => cell(if b["isbn13"].is_null() { &b["isbn10"] } else { &b["isbn13"] }),
        "ISBNs" => { let v: Vec<String> = [&b["isbn13"], &b["isbn10"]].into_iter().filter(|v| !v.is_null()).map(cell).collect(); if v.is_empty() { String::new() } else { format!("[{}]", v.join(", ")) } }
        "Subjects" => cell(&b["genere"]), "Dewey Decimal" => cell(&b["classificazione_dewey"]), "Copies" => cell(&b["copie_totali"]), "From Where" => cell(&b["from_where"]),
        "Lending Patron" => loan.map(|l| cell(&l["persona"])).unwrap_or_default(),
        "Lending Status" => if loan.is_some() { "Checked out".into() } else { String::new() },
        "Lending Start" => loan.map(|l| cell(&l["data_prestito"])).unwrap_or_default(),
        "Lending End" => loan.map(|l| cell(&l["data_scadenza"])).unwrap_or_default(),
        "List Price" => cell(&b["prezzo"]), "Value" => cell(&b["value"]), "Condition" => cell(&b["condition_lt"]), "ISSN" => cell(&b["issn"]),
        "Series" => { let s = cell(&b["collana"]); let n = cell(&b["numero_serie"]); if s.is_empty() || n.is_empty() { s } else { format!("{s} ; {n}") } }
        h => EXTRA.iter().find(|(x, _)| *x == h).map(|(_, k)| cell(&b["extra"][*k])).unwrap_or_default(),
    }).collect())
}

// ---- backup ----------------------------------------------------------------

pub(crate) const DB_NAME: &str = "biblioteca.db";
pub(crate) const LIMIT: u64 = 4 * 1024 * 1024 * 1024;
/// No picture of the library is larger.
pub(crate) const COVER: u64 = 10 * 1024 * 1024;

fn unsaved(e: zip::result::ZipError) -> Error {
    Error::new(500, "Errore di lettura o scrittura su disco.").with(json!({ "detail": e.to_string() }))
}
fn unread(d: impl std::fmt::Display) -> Error { Error::new(500, "La copia non si rilegge: riprova, o scegli un altro disco.").with(json!({ "detail": d.to_string() })) }

/// The whole library in one file, one picture at a time, read again before it takes its name.
pub fn backup_to(app: &App, dest: &Path) -> Res<()> { let all = digital::in_copies(&app.db())?; backup_with(app, dest, all) }

/// `files`: the digital files go in too, as they are.
pub fn backup_with(app: &App, dest: &Path, files: bool) -> Res<()> { backup_sealed(app, dest, files, None).map(drop) }

/// `word`: only who knows it opens the copy (sealed.rs). Gives what was found in the copy when it was read again:
/// a file that takes its name here has been read to its end, and the library in it has been opened.
pub fn backup_sealed(app: &App, dest: &Path, files: bool, word: Option<&str>) -> Res<Value> {
    let word = word.filter(|w| !w.is_empty());
    if let Some(w) = word { sealed::good(w)?; }
    let _one = app.files();
    let mut part = dest.as_os_str().to_owned();
    part.push(".parte");
    let part = Temp(part.into());
    let Some(word) = word else {
        let found = pack(app, &part.0, files)?;
        std::fs::rename(&part.0, dest)?;
        return Ok(found);
    };
    // in clear it exists only beside the library, for as long as this lasts, and never where the copy goes
    let plain = Temp(app.dir.join("copia-in-chiaro.tmp"));
    let mut found = pack(app, &plain.0, files)?;
    let weighs = std::fs::metadata(&plain.0)?.len();
    let out = sealed::seal(&mut std::fs::File::open(&plain.0)?, std::io::BufWriter::new(crate::anew(&part.0)?), word)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    // what was sealed is opened again with the same passphrase, from the disk: it gives back the same bytes, to the last
    let mut same = Same { with: std::io::BufReader::new(std::fs::File::open(&plain.0)?), is: true };
    let n = sealed::open(std::io::BufReader::new(std::fs::File::open(&part.0)?), &mut same, word).map_err(|e| unread(e.msg))?;
    if !same.is || n != weighs { return Err(unread("sealed")); }
    found["cifrata"] = json!(true);
    found["byte"] = json!(std::fs::metadata(&part.0)?.len());
    std::fs::rename(&part.0, dest)?;
    Ok(found)
}

/// Compares what is written to it with a file, a piece at a time.
struct Same<R> { with: R, is: bool }
impl<R: Read> std::io::Write for Same<R> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut mine = vec![0; b.len()];
        if self.with.read_exact(&mut mine).is_err() || mine != b { self.is = false; }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// Writes the copy in `to` and reads it again from the disk. What it gives is the outcome of that reading (verify.rs).
fn pack(app: &App, to: &Path, files: bool) -> Res<Value> {
    let db = Temp(app.dir.join("copia.tmp"));
    let _ = std::fs::remove_file(&db.0);
    copies::clean(&app.db(), &db.0)?;
    let names: Vec<String> = copies::covers_of(&rusqlite::Connection::open(&db.0)?)?.into_iter().filter(|n| safe_name(n) || archives::is_file(n) || attachments::is_file(n) || crate::emeroteca::is_file(n)).collect();
    let own = if files { own_files(&rusqlite::Connection::open(&db.0)?)? } else { vec![] };
    let mut z = zip::ZipWriter::new(crate::anew(to)?);
    let pack = zip::write::SimpleFileOptions::default().large_file(true);
    let plain = pack.compression_method(zip::CompressionMethod::Stored);
    z.start_file(DB_NAME, pack).map_err(unsaved)?;
    std::io::copy(&mut std::fs::File::open(&db.0)?, &mut z)?;
    for n in &names {
        // a picture whose file is gone is not a reason to have no copy at all
        let Ok(mut f) = std::fs::File::open(app.dir.join("copertine").join(n)) else { continue };
        z.start_file(format!("copertine/{n}"), plain).map_err(unsaved)?;
        std::io::copy(&mut f, &mut z)?;
    }
    for n in &own {
        let Ok(mut f) = std::fs::File::open(digital::folder(app).join(n)) else { continue };
        z.start_file(format!("{}/{n}", digital::DIR), plain).map_err(unsaved)?;
        std::io::copy(&mut f, &mut z)?;
    }
    z.finish().map_err(unsaved)?.sync_all()?;
    let found = crate::verify::file(app, to, None)?;
    // a copy that lacks a picture which could not be read is still a copy, and says what it lacks; one that does not read back is none
    if found["ok"] == false && found["mancanti"].is_null() { return Err(unread(format!("{} {}", found["errore"].as_str().unwrap_or(""), found["dettaglio"].as_str().unwrap_or("")))); }
    Ok(found)
}

pub(crate) fn own_files(c: &rusqlite::Connection) -> Res<Vec<String>> {
    let mut v = std::collections::HashSet::new();
    digital::names(c, &mut v)?;
    Ok(v.into_iter().filter(|n| digital::is_file(n)).collect())
}
/// Brings the digital files that are not there yet into a folder beside the copies. What is there is never touched.
pub fn mirror(app: &App, to: &Path) -> Res<()> {
    let own = own_files(&app.db())?;
    if own.is_empty() { return Ok(()); }
    std::fs::create_dir_all(to)?;
    for n in own {
        let (from, dest, part) = (digital::folder(app).join(&n), to.join(&n), to.join(format!("{n}.parte")));
        let Ok(size) = std::fs::metadata(&from).map(|m| m.len()) else { continue };
        if std::fs::metadata(&dest).is_ok_and(|m| m.len() == size) { continue; }
        if let Err(e) = std::fs::File::open(&from).and_then(|mut f| std::io::copy(&mut f, &mut crate::anew(&part)?)).and_then(|_| std::fs::rename(&part, &dest)) { let _ = std::fs::remove_file(&part); return Err(e.into()); }
    }
    Ok(())
}

/// Reads a copy again from the disk: every file in it, and the library itself.
pub fn verify(app: &App, file: &Path) -> Res<()> {
    let found = crate::verify::file(app, file, None)?;
    if found["ok"] == true { Ok(()) } else { Err(unread(format!("{} {}", found["errore"].as_str().unwrap_or(""), found["dettaglio"].as_str().unwrap_or("")))) }
}

/// Replaces the whole library with a backup. A copy of what is here now is made first.
pub fn restore(app: &App, from: impl Read + Seek) -> Res<Value> { restore_within(app, from, LIMIT) }
/// The same from a file on the disk: the digital files that are not in it may be in the folder beside it.
pub fn restore_file(app: &App, from: &Path) -> Res<Value> { restore_file_with(app, from, None) }
/// `word`: the passphrase of a sealed copy. Without it such a copy is refused, and the answer says that it is asked for.
pub fn restore_file_with(app: &App, from: &Path, word: Option<&str>) -> Res<Value> {
    let plain = opened(app, from, word)?;
    let mut v = restore(app, std::io::BufReader::new(std::fs::File::open(plain.as_ref().map_or(from, |t| t.0.as_path()))?))?;
    let beside = from.parent().map(|p| p.join(digital::DIR));
    let mut lost = 0;
    for n in own_files(&app.db())? {
        let to = digital::folder(app).join(&n);
        if to.is_file() { continue; }
        let part = digital::folder(app).join(format!("{n}.parte"));
        if beside.as_ref().map(|b| b.join(&n)).filter(|f| f.is_file()).is_none_or(|f| std::fs::metadata(&f).is_ok_and(|m| digital::room(&digital::folder(app), m.len()).is_err()) || std::fs::copy(f, &part).and_then(|_| std::fs::rename(&part, &to)).is_err()) { lost += 1; }
    }
    v["digitali_mancanti"] = json!(lost);
    Ok(v)
}

/// A sealed copy taken out of its seal, whole, into a file of its own beside the library; None for one that is not sealed.
/// A wrong passphrase, or a file cut short, stops here: nothing of it is believed before its last piece, and the
/// library in use has not been touched.
pub(crate) fn opened(app: &App, from: &Path, word: Option<&str>) -> Res<Option<Temp>> {
    if !sealed::is_file(from)? { return Ok(None); }
    let word = word.filter(|w| !w.is_empty()).ok_or_else(sealed::missing)?;
    digital::room(&app.dir, std::fs::metadata(from)?.len())?;
    let plain = crate::verify::temp(&app.dir, "copia-aperta");
    let mut to = std::io::BufWriter::new(crate::anew(&plain.0)?);
    sealed::open(std::io::BufReader::new(std::fs::File::open(from)?), &mut to, word)?;
    std::io::Write::flush(&mut to)?;
    Ok(Some(plain))
}

/// What the page sends, as it arrives: a copy in clear, or a sealed one with its passphrase.
/// `trial`: nothing is replaced. The copy is opened as a restore opens it, and what was found is said.
pub fn restore_sent(app: &App, body: &[u8], word: Option<&str>, trial: bool) -> Res<Value> {
    if !sealed::is(body) && !trial { return restore(app, std::io::Cursor::new(body)); }
    // on the disk, for whoever reads files: out of its seal if it has one
    let file = crate::verify::temp(&app.dir, "copia-aperta");
    if sealed::is(body) {
        let word = word.filter(|w| !w.is_empty()).ok_or_else(sealed::missing)?;
        digital::room(&app.dir, body.len() as u64)?;
        let mut to = std::io::BufWriter::new(crate::anew(&file.0)?);
        sealed::open(body, &mut to, word)?;
        std::io::Write::flush(&mut to)?;
    } else { std::fs::write(&file.0, body)?; }
    if !trial { return restore(app, std::io::BufReader::new(std::fs::File::open(&file.0)?)); }
    let mut found = crate::verify::file(app, &file.0, None)?;
    if sealed::is(body) { found["cifrata"] = json!(true); found["byte"] = json!(body.len()); }
    Ok(found)
}

/// `limit`: how much the whole file may become once unpacked, library and covers together.
pub fn restore_within(app: &App, mut from: impl Read + Seek, limit: u64) -> Res<Value> {
    let _one = app.files();
    let weighs = from.seek(std::io::SeekFrom::End(0))?;
    from.rewind()?;
    let bad = |_| Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.");
    let big = || Error::new(413, "Il file è troppo grande.");
    let mut z = zip::ZipArchive::new(from).map_err(bad)?;
    let tmp = Temp(app.dir.join("ripristino.tmp"));
    let mut wrote: Vec<std::path::PathBuf> = vec![];
    let done = (|| -> Res<Value> {
        let n = std::io::copy(&mut z.by_name(DB_NAME).map_err(bad)?.take(limit + 1), &mut std::fs::File::create(&tmp.0)?)?;
        if n > limit { return Err(big()); }
        let mut left = limit - n;
        let src = db::open_existing(&tmp.0)?;
        tidy_up(&src)?;
        // only the covers a book names: whatever else the file carries stays in it
        let named = copies::covers_of(&src)?;
        let names: Vec<String> = z.file_names().filter_map(|n| n.ok()?.strip_prefix("copertine/").map(String::from)).filter(|n| named.contains(n)).collect();
        for n in names {
            let (whole, any) = (archives::is_file(&n) || crate::emeroteca::is_file(&n), attachments::is_file(&n));
            let most = if whole || any { archives::LARGEST as u64 } else { COVER }.min(left);
            let mut img = vec![];
            z.by_name(&format!("copertine/{n}")).map_err(bad)?.take(most + 1).read_to_end(&mut img)?;
            if img.len() as u64 > most { return Err(big()); }
            left -= img.len() as u64;
            let to = app.dir.join("copertine").join(n);
            // the name of a picture is never used twice: one already here is the same
            if (any || crate::scrape::image_kind(&img).is_some() || whole && archives::file_kind(&img).is_some()) && !to.exists() {
                wrote.push(to.clone());
                std::fs::write(to, img)?;
            }
        }
        digital::known(&app.db(), &src)?;
        // these are as large in the file as outside it: nothing small becomes something that fills the disk
        let (mut own, mut sum) = (vec![], 0u64);
        for n in own_files(&src)? {
            let to = digital::folder(app).join(&n);
            if to.exists() { continue; }
            let Ok(f) = z.by_name(&format!("{}/{n}", digital::DIR)) else { continue };
            sum = sum.saturating_add(f.size());
            if f.size() > digital::LARGEST || sum > weighs || f.size() != f.compressed_size() || f.compression() != zip::CompressionMethod::Stored { return Err(big()); }
            own.push((n, to, f.size()));
        }
        if !own.is_empty() && z.has_overlapping_entries().map_err(bad)? { return Err(Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.")); }
        digital::room(&digital::folder(app), sum)?;
        for (n, to, size) in own {
            wrote.push(to.clone());
            let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?;
            if std::io::copy(&mut z.by_name(&format!("{}/{n}", digital::DIR)).map_err(bad)?.take(size), &mut out)? != size { return Err(big()); }
        }
        replace(app, &src)
    })();
    if done.is_err() { wrote.iter().for_each(|f| { let _ = std::fs::remove_file(f); }); }
    done
}

/// Takes out of a library what somebody else may have put in it.
pub(crate) fn tidy_up(c: &Connection) -> Res<()> {
    // a file made by others must not point outside the folder of the covers
    for (t, col) in copies::PICTURES {
        for x in catalog::rows(c, &format!("SELECT id, {col} AS n FROM {t} WHERE {col} IS NOT NULL"), &[])? {
            if x["n"].as_str().is_some_and(|n| match t { "archivio_file" => archives::is_file(n), "allegati" => attachments::is_file(n), _ if col == "pdf" => crate::emeroteca::is_file(n), _ => safe_name(n) }) { continue; }
            let id = [x["id"].as_i64()];
            // a row that is nothing but its picture goes with it
            if c.execute(&format!("UPDATE {t} SET {col} = NULL WHERE id = ?"), id).is_err() { c.execute(&format!("DELETE FROM {t} WHERE id = ?"), id)?; }
        }
    }
    digital::tidy_up(c)?;
    types::mend(c)?;
    // nor hold genres that stand under one another in a ring
    let lost = "id NOT IN (WITH RECURSIVE t(id) AS (SELECT id FROM generi WHERE parent_id IS NULL UNION SELECT g.id FROM generi g JOIN t ON g.parent_id = t.id) SELECT id FROM t)";
    c.execute_batch(&format!("UPDATE OR IGNORE main.generi SET parent_id = NULL WHERE {lost}; DELETE FROM main.generi WHERE {lost};"))?;
    crate::emeroteca::mend(c)?;
    crate::places::mend(c)
}

/// Puts `src` in place of the library in use, which is copied first. What belongs to this computer stays.
/// `src` is written: it is a copy made for this, never the file somebody keeps.
pub fn replace(app: &App, src: &rusqlite::Connection) -> Res<Value> {
    let _all = crate::readers::As::new(crate::readers::ALL);
    let mut c = app.db();
    let before = copies::make(app, &c, "ripristino")?;
    // the keys of this computer go into the library that arrives, and only then it takes the place of the one in use:
    // that is one step, taken whole or not at all, and there is no moment in which the keys here are those of the file
    let keys = catalog::rows(&c, &format!("SELECT chiave, valore FROM impostazioni WHERE {}", of_here()), &[])?;
    let t = src.unchecked_transaction()?;
    t.execute(&format!("DELETE FROM main.impostazioni WHERE {}", of_here()), [])?;
    for k in keys { db::set_setting(&t, k["chiave"].as_str().unwrap(), k["valore"].as_str().unwrap_or(""))?; }
    crate::readers::orphans(&t)?;
    let n: i64 = t.query_row("SELECT count(*) FROM main.libri WHERE deleted_at IS NULL", [], |r| r.get(0))?;
    t.commit()?;
    rusqlite::backup::Backup::new(src, &mut c)?.run_to_completion(500, std::time::Duration::ZERO, None)?;
    // the words read in the files were of the library that has just left
    crate::fulltext::forget(&app.dir);
    Ok(json!({ "libri": n, "copia_precedente": before }))
}

/// They belong to this computer: never in a copy, never from one. The address goes with its key, or a copy
/// prepared by somebody else could choose where mine is sent.
pub const KEYS: &str = "'estensioni', 'cartelle_seguite', 'calibre_programma', 'lettori_cartella', 'lettori_posta', 'lettori_accessi', 'posta_server', 'posta_porta', 'posta_utente', 'posta_password', 'posta_mittente', 'cartelle_lette', 'rete_file', 'librarything_key', 'bgg_token', 'discogs_token', 'google_key', 'tmdb_key', 'omdb_key', 'comicvine_key', 'europeana_key', 'custom_key', 'custom_url', 'cartella_copie', 'cartella_note', 'pagina_cartella', 'ultima_copia_esterna', 'ultimo_backup', 'copie_verifica', 'copie_cifrate', 'copie_parola', 'servizi_spenti', 'rete_accesa', 'api_accesa', 'api_chiavi', 'rete_porta', 'rete_password', 'rete_dispositivi', 'cronometro', 'lettore_ora', 'prestiti_collegamenti', 'amici_chiavi', 'jellyfin', 'mastodon', 'avvisi', 'blocco', 'blocco_dopo', 'blocco_nascosta', 'icona_barra', 'resta_aperto'";
/// The same as a condition on the settings: the timer of each person is of this computer like the one of who keeps it.
pub fn of_here() -> String { format!("(chiave IN ({KEYS}) OR chiave LIKE 'cronometro@%' OR chiave LIKE 'mastodon@%')") }

fn cover_file(app: &App, n: &str) -> Option<Vec<u8>> {
    std::fs::read(app.dir.join("copertine").join(Some(n).filter(|n| safe_name(n))?)).ok()
}

pub fn safe_name(n: &str) -> bool {
    re!(r"\A[0-9A-Za-z_-]{1,80}\.(?:jpg|png|gif|webp)\z").is_match(n)
}
