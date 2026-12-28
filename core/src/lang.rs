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

/// "it" -> "Italiano", to show beside a text.
pub fn native(code: &str) -> Option<&'static str> { ALIASES.iter().find(|(_, a)| a[0] == code).map(|(n, _)| *n) }

/// "Italiano, English" -> ["it", "en"]: the languages of an edition as the catalogues and the settings name them.
pub fn codes(v: &str) -> Vec<String> { v.split(',').map(|p| code(text::trim(p))).filter(|c| !c.is_empty()).collect() }

/// The little words a text in each language is full of. One that several languages share is in the list of each, and weighs that much less.
/// Dutch, Portuguese, Swedish and Norwegian are here so that their texts are not taken for German, Spanish or Danish.
const LITTLE: [(&str, &str); 11] = [
    ("it", "il lo la i gli le un uno una di del dello della dei degli delle a al alla ai alle da dal dalla dai in nel nella nei nelle su sul sulla con per tra fra e ed o ma che chi cui non più come anche è sono era ha hanno si se suo sua suoi sue questo questa quando dove dopo ogni loro l dell all nell sull dall"),
    ("en", "the of and to in is that it was for with as his her on by this from are which at be an he she they their has have had not but who its into when were been one all about a or will would there what so if than them these after also we you can more how through between during"),
    ("fr", "le la les un une des du de d l et est que qu qui dans pour pas sur au aux avec ce cette ces son sa ses il elle ils nous vous par plus mais comme ou où se ne en était sont leur leurs à a été y on je j n s c tout être fait entre après sous"),
    ("de", "der die das und ist in den von zu mit sich des auf für nicht ein eine einen einem einer eines als auch es an er sie dem im wird aus bei nach wie oder zum zur um über hat dass war sind noch nur durch wenn so aber vor bis seine seiner ihr ihre wir ich kann man am vom werden wurde"),
    ("es", "el la los las un una unos unas de del al que y e o en es por con para su sus se no lo le como más pero este esta estos entre cuando muy sin sobre también fue ha han son desde hasta donde quien todo era ser sí ya a hay está qué"),
    ("ca", "el la els les un una uns unes de del dels al als que i o en és per amb seu seva seus no es com més però aquest aquesta aquests entre quan molt sense sobre també va ha han són des fins on qui tot era ser a hi pel pels d l s n ja què dins així"),
    ("da", "og i at det en et den til er som på de med han af for ikke der var har hun om fra sig men eller hvad jeg vi kan blev sin efter også ved hans havde deres bliver blandt dem denne dette under mod hvor når over ud op da nu skal være sit sine mellem kun uden meget noget nogle mere hende hendes mig ind gennem været anden bog mand"),
    ("pt", "o a os as um uma uns umas de do da dos das em no na nos nas que e ou por com para seu sua seus suas se não como mais mas este esta entre quando muito sem sobre também foi ha são desde até onde quem tudo era ser é à ao aos pelo pela já está"),
    ("nl", "de het een en van in is dat op te zijn voor met die niet aan er om ook als dan maar bij uit nog naar door over ze hij zij was werd wordt heeft hebben tot of deze dit zich haar hun wat kan meer je ik we u onder tussen"),
    ("sv", "och i att det en ett den till är som på de med han av för inte där var har hon om från sig men eller vad jag vi kan blev sin efter också vid hans hade deras blir bland dem denna detta under mot när över ut upp nu ska vara mellan bara utan mycket något några mer henne hennes mig in genom varit annan bok man"),
    ("no", "og i at det en et den til er som på de med han av for ikke der var har hun om fra seg men eller hva jeg vi kan ble sin etter også ved hans hadde deres blir blant dem denne dette under mot hvor når over ut opp da nå skal være å mellom bare uten mye noe noen mer henne hennes meg inn gjennom vært annen bok mann"),
];

/// The language a text is written in, as its ISO 639-1 code, when its little words leave no doubt.
/// A title, a list of subjects, a few names say nothing: no answer is better than a wrong one, and who asks must do without.
pub fn guess(text: &str) -> Option<&'static str> {
    use std::{collections::HashMap, sync::LazyLock};
    static WHOSE: LazyLock<HashMap<&str, Vec<usize>>> = LazyLock::new(|| {
        let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
        for (l, (_, words)) in LITTLE.iter().enumerate() {
            for w in words.split(' ') { let of = m.entry(w).or_default(); if !of.contains(&l) { of.push(l); } }
        }
        m
    });
    let (mut weight, mut hits, mut seen, mut all) = ([0f32; LITTLE.len()], [0usize; LITTLE.len()], vec![vec![]; LITTLE.len()], 0);
    // a page of it says as much as the whole
    for w in text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).take(400) {
        all += 1;
        let Some((w, of)) = WHOSE.get_key_value(w.to_lowercase().as_str()) else { continue };
        for l in of {
            weight[*l] += 1.0 / of.len() as f32;
            hits[*l] += 1;
            if !seen[*l].contains(w) { seen[*l].push(*w); }
        }
    }
    let best = (0..LITTLE.len()).max_by(|a, b| weight[*a].total_cmp(&weight[*b]))?;
    let next = (0..LITTLE.len()).filter(|l| *l != best).map(|l| weight[l]).fold(0.0, f32::max);
    // four different little words, one word in five, and well ahead of the nearest language: names with "van", "de" and "der" are no Dutch
    (seen[best].len() >= 4 && hits[best] * 5 >= all && weight[best] >= next * 1.3 + 0.6).then_some(LITTLE[best].0)
}
