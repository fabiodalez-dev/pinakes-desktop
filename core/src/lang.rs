//! Languages: the native names Pinakes stores, and its aliases (CsvImportController::validateLanguage).
use crate::text;

pub const NATIVE: [&str; 27] = [
    "Italiano", "English", "Français", "Deutsch", "Español", "Português", "Русский", "中文", "日本語", "العربية",
    "Nederlands", "Svenska", "Norsk", "Dansk", "Suomi", "Polski", "Čeština", "Magyar", "Română", "Ελληνικά",
    "Türkçe", "עברית", "हिन्दी", "한국어", "ไทย", "Latina", "Català",
];

/// native, ISO 639-1, Italian name, English name, ISO 639-2 codes the catalogues send
const ALIASES: [(&str, &[&str]); 27] = [
    ("Italiano", &["it", "italiano", "italian", "ita"]),
    ("English", &["en", "inglese", "english", "eng"]),
    ("Français", &["fr", "francese", "french", "fre", "fra"]),
    ("Deutsch", &["de", "tedesco", "german", "ger", "deu"]),
    ("Español", &["es", "spagnolo", "spanish", "spa"]),
    ("Português", &["pt", "portoghese", "portuguese", "por"]),
    ("Русский", &["ru", "russo", "russian", "rus"]),
    ("中文", &["zh", "cinese", "chinese", "chi", "zho"]),
    ("日本語", &["ja", "giapponese", "japanese", "jpn"]),
    ("العربية", &["ar", "arabo", "arabic", "ara"]),
    ("Nederlands", &["nl", "olandese", "dutch", "dut", "nld"]),
    ("Svenska", &["sv", "svedese", "swedish", "swe"]),
    ("Norsk", &["no", "norvegese", "norwegian", "nor"]),
    ("Dansk", &["da", "danese", "danish", "dan"]),
    ("Suomi", &["fi", "finlandese", "finnish", "fin"]),
    ("Polski", &["pl", "polacco", "polish", "pol"]),
    ("Čeština", &["cs", "ceco", "czech", "cze", "ces"]),
    ("Magyar", &["hu", "ungherese", "hungarian", "hun"]),
    ("Română", &["ro", "rumeno", "romanian", "rum", "ron"]),
    ("Ελληνικά", &["el", "greco", "greek", "gre", "ell"]),
    ("Türkçe", &["tr", "turco", "turkish", "tur"]),
    ("עברית", &["he", "ebraico", "hebrew", "heb"]),
    ("हिन्दी", &["hi", "hindi", "hin"]),
    ("한국어", &["ko", "coreano", "korean", "kor"]),
    ("ไทย", &["th", "thai", "tha"]),
    ("Latina", &["la", "latino", "latin", "lat"]),
    ("Català", &["ca", "catalano", "catalan", "cat", "valenciano"]),
];

/// Comma-separated list to native names; unknown languages are kept in title case.
/// Empty stays empty: a missing language is not Italian by assumption.
pub fn normalize(v: &str) -> String {
    let mut out: Vec<String> = vec![];
    // "Italiano e Francese" is two languages when both halves are one
    let known = |p: &str| { let l = text::trim(p).to_lowercase(); ALIASES.iter().any(|(n, a)| a.contains(&l.as_str()) || n.to_lowercase() == l) };
    let joined = re!(r"(?i)\s+(?:e|and|et|und|og)\s+|[;/&]");
    let v = v.split(',').map(|p| if joined.split(p).all(known) { joined.replace_all(p, ",").into_owned() } else { p.into() }).collect::<Vec<_>>().join(",");
    for p in v.split(',') {
        let p = text::trim(p);
        if p.is_empty() {
            continue;
        }
        let l = p.to_lowercase();
        let n = ALIASES
            .iter()
            .find(|(n, a)| a.contains(&l.as_str()) || n.to_lowercase() == l)
            .map(|(n, _)| n.to_string())
            .unwrap_or_else(|| text::title_case(p));
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out.join(", ")
}

/// "Italiano" -> "it", for a file that others read; one not in the list stays as it is.
pub fn code(v: &str) -> String { ALIASES.iter().find(|(n, _)| *n == v).map_or_else(|| v.to_lowercase(), |(_, a)| a[0].into()) }

/// "Deutsch" -> "German", as LibraryThing writes languages.
pub fn english(v: &str) -> String {
    ALIASES.iter().find(|(n, _)| *n == v).map(|(_, a)| text::title_case(if a.len() > 3 { a[2] } else { a[1] })).unwrap_or_else(|| v.into())
}
