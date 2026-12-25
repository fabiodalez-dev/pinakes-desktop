//! Port of App\Support\MediaLabels (type resolution).

/// The kinds the program comes with; those made at home are in `types`.
pub const TYPES: [&str; 8] = ["libro", "disco", "audiolibro", "dvd", "fumetto", "videogioco", "gioco", "altro"];
/// Those that Pinakes on the web has.
pub const WEB: [&str; 5] = ["libro", "disco", "audiolibro", "dvd", "altro"];
const MUSIC: [&str; 7] = ["cdaudio", "compactdisc", "vinile", "vinyl", "cassetta", "cassette", "audiocassetta"];

fn candidates(v: &str) -> Vec<String> {
    let t = crate::text::trim(v);
    if t.is_empty() {
        return vec![];
    }
    let l = t.to_ascii_lowercase();
    let mut out = vec![l.clone()];
    for c in [re!(r"[\s-]+").replace_all(&l, "_").into_owned(), re!(r"[\s\-_]+").replace_all(&l, "").into_owned()] {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn normalize(v: &str) -> Option<&'static str> {
    for c in candidates(v) {
        let c = c.as_str();
        if let Some(t) = TYPES.iter().find(|t| **t == c) {
            return Some(t);
        }
        match c {
            "book" | "books" | "paperback" | "hardcover" | "hardback" | "cartaceo" | "print" | "printed" => return Some("libro"),
            "disc" | "record" | "album" | "cd" | "cdaudio" | "compactdisc" | "vinyl" | "vinile" | "lp" | "cassette" | "cassetta"
            | "audiocassetta" => return Some("disco"),
            "audiobook" | "audiobooks" => return Some("audiolibro"),
            "bluray" | "blu_ray" | "bluraydisc" | "blu_ray_disc" | "uhd" | "4k" | "4k_uhd" | "4kuhd" | "vhs" | "videocassetta"
            | "videocassette" | "videodisc" | "videodisco" | "movie" | "movies" | "film" | "films" | "film_e_video" | "filmevideo" => {
                return Some("dvd")
            }
            "comic" | "comics" | "comic_book" | "comicbook" | "fumetti" | "graphic_novel" | "graphicnovel" | "manga" | "bd" | "bande_dessinée" | "tegneserie" => return Some("fumetto"),
            "videogame" | "videogames" | "video_game" | "video_games" | "videogiochi" | "jeu_vidéo" | "videospiel" | "videospil" => return Some("videogioco"),
            "boardgame" | "boardgames" | "board_game" | "board_games" | "gioco_da_tavolo" | "giochi_da_tavolo" | "jeu_de_société" | "brettspiel" | "brætspil" => return Some("gioco"),
            "other" => return Some("altro"),
            _ => {}
        }
    }
    None
}

pub fn resolve(formato: &str, tipo: &str) -> &'static str {
    normalize(tipo).unwrap_or_else(|| infer(formato))
}

fn video(f: &str) -> Option<&'static str> {
    let l = f.to_ascii_lowercase().replace('_', " ");
    if re!(r"(?-u:\b)(?:4k(?:uhd)?|uhd|ultra[ -]?hd)(?-u:\b)").is_match(&l) {
        return Some("uhd");
    }
    if re!(r"blu[ -]?ray").is_match(&l) {
        return Some("blu-ray");
    }
    if re!(r"(?-u:\b)vhs(?-u:\b)").is_match(&l) {
        return Some("vhs");
    }
    ["videocassett", "dvd", "videodisc"].into_iter().find(|t| l.contains(t))
}

fn audio_carrier(formato: &str, v: &str) -> bool {
    let l = formato.to_ascii_lowercase();
    let c = re!(r"[\s\-_]+").replace_all(&l, "").replace("videocassett", "");
    let tape = v == "vhs" || v == "videocassett";
    if tape && (c.contains("audiocassett") || c.contains("musicassett")) {
        return true;
    }
    if MUSIC.iter().any(|m| !(tape && m.contains("cassett")) && c.contains(m)) {
        return true;
    }
    // whole words only: "cd" is not "cd-rom", "lp" is not "help"
    re!(r"(?:^|[^a-z0-9])(cd|lp)([^a-z0-9]?)(rom)?").captures_iter(&l).any(|m| {
        let end = m.get(1).unwrap().end();
        let next = l[end..].chars().next();
        let rom = &m[1] == "cd" && re!(r"^[\s_-]?rom").is_match(&l[end..]);
        !rom && !next.is_some_and(|n| n.is_ascii_alphanumeric())
    })
}

pub fn infer(formato: &str) -> &'static str {
    if formato.is_empty() {
        return "libro";
    }
    if let Some(t) = normalize(formato) {
        return t;
    }
    let cs = candidates(formato);
    for c in &cs {
        if c.contains("audiolibro") || c.contains("audiobook") {
            return "audiolibro";
        }
        if let Some(v) = video(c) {
            return if audio_carrier(formato, v) { "disco" } else { "dvd" };
        }
        if MUSIC.iter().any(|m| c.contains(m)) || c == "cd" || c == "lp" {
            return "disco";
        }
        if c.contains("other") || c.contains("altro") {
            return "altro";
        }
        if ["book", "paperback", "hardcover", "hardback"].iter().any(|w| c.contains(w)) {
            return "libro";
        }
    }
    if cs.iter().any(|c| re!(r"(?i)(?-u:\b)(?:music|musik)(?-u:\b)").is_match(c)) {
        return "disco";
    }
    "libro"
}
