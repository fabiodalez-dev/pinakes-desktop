//! The whole list of the library in one file, for the phone away from home: is it already there, where is it, is it wanted.
//! A page served at home over plain http cannot stay on a phone by itself (browsers keep pages only from secure
//! addresses), so it is a file that is saved. It needs nothing else: the list reads without scripts too, and with them it
//! is searched and one writes down what is found in a shop, to bring it home later.
use crate::{catalog, db, home, print, text, App, Error, Reply, Req, Res};
use html_escape::encode_quoted_attribute as attr;
use serde_json::{json, Value};

const MOST: usize = 50_000;

pub fn page(app: &App) -> Res<Reply> {
    let (mut items, w, name) = {
        let c = app.db();
        let items = catalog::list(&c, &Req::new("GET", "/api/books", vec![]), true)?["items"].as_array_mut().map(std::mem::take).unwrap_or_default();
        let w = crate::words::Words::of(&c)?;
        let name = db::setting(&c, "nome")?.filter(|s| !s.is_empty()).unwrap_or_else(|| w.say("La mia biblioteca"));
        (items, w, name)
    };
    if items.is_empty() { return Err(Error::new(422, "La biblioteca è vuota.")); }
    if items.len() > MOST { return Err(Error::new(422, "Sono troppi titoli per un solo file.")); }
    let danish = w.lang == "da";
    items.sort_by_cached_key(|b| (text::sort_key(b["autori"][0]["nome"].as_str().unwrap_or("\u{10ffff}"), danish), text::sort_key(b["titolo"].as_str().unwrap_or(""), danish)));
    let e = |s: &str| attr(s).into_owned();
    let mut list = String::new();
    for b in &items {
        let wish = b["is_desiderata"] == 1;
        let state = if wish { w.say("Desiderato") } else if b["prestate"].as_i64().unwrap_or(0) > 0 { w.say("In prestito") } else { String::new() };
        list += &format!("<li data-i=\"{}\"{}><b>{}</b><span>{}</span><small>{}</small>{}</li>\n", b["id"], if wish { " data-d" } else { "" }, e(&print::title(b)), e(&print::who(b)), e(&print::about(b)), if state.is_empty() { String::new() } else { format!("<em>{}</em>", e(&state)) });
    }
    let say = json!({
        "nothing": w.say("Nessun risultato: il titolo non è in questa copia."), "found": w.say("Risultati: {n}"), "all": w.say("Titoli: {n}"),
        "wish": w.say("Da comprare"), "bought": w.say("Comprato"), "off": w.say("Togli"), "add": w.say("Aggiungi «{t}» all’elenco"), "copied": w.say("Copiato."),
        "lost": w.say("Questo programma non conserva l’elenco: copialo prima di chiudere la pagina."), "clear": w.say("Svuotare l’elenco?"),
        "home": if home::is_open(app) { json!(home::place(app)) } else { Value::Null },
    });
    let out = format!("<!doctype html>\n<html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta name=\"color-scheme\" content=\"light dark\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">\
<title>{name}</title>\n<style>{css}</style></head><body>\n<header><h1>{name}</h1><p>{when}</p>\
<div id=\"cerca\" hidden><input type=\"search\" aria-label=\"{search}\" placeholder=\"{search}\" autocomplete=\"off\"><p role=\"status\" id=\"n\"></p><button type=\"button\" id=\"piu\" hidden></button></div></header><main>\n\
<section id=\"trovati\" hidden><h2>{found}</h2><p id=\"persi\" hidden></p><ul></ul><p><a id=\"casa\" hidden>{bring}</a> <button type=\"button\" id=\"copia\">{copy}</button> <button type=\"button\" id=\"svuota\">{clear}</button></p><p>{how}</p></section>\n\
<ul id=\"tutti\">\n{list}</ul></main>\n<script type=\"application/json\" id=\"parole\">{words}</script>\n<script>{js}</script></body></html>\n",
        lang = e(&w.lang), name = e(&name), css = include_str!("pocket.css"), js = include_str!("pocket.js"),
        when = e(&w.say("Copia del {d}. Titoli: {n}.").replace("{d}", &w.day(&catalog::today())).replace("{n}", &items.len().to_string())),
        search = e(&w.say("Titolo, autore o ISBN")), found = e(&w.say("Da portare a casa")), bring = e(&w.say("Apri la biblioteca con questo elenco")), copy = e(&w.say("Copia l’elenco")), clear = e(&w.say("Svuota")),
        how = e(&w.say("Il collegamento funziona dalla rete di casa, con il programma aperto. L’elenco copiato si incolla nella pagina «In tasca» della biblioteca.")),
        words = say.to_string().replace('<', "\\u003c"));
    Ok(Reply::File { name: format!("pinakes-{}.html", w.say("in tasca").replace(' ', "-")), mime: "text/html; charset=utf-8".into(), bytes: out.into_bytes() })
}
