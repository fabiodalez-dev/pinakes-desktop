//! A small reader of XML and HTML as they come out of other people's files. It never fails, never follows an entity or
//! an address, and takes time and memory in proportion to what it is given: what is wrong in a file is only put aside.

pub enum Node { El(El), Text(String), /** A comment, a declaration: as it was written. */ Raw(String) }
#[derive(Default)]
pub struct El { pub name: String, pub attrs: Vec<(String, String)>, pub kids: Vec<Node> }

/// Deeper than this nobody writes: what is inside comes out beside.
const DEEP: usize = 200;
/// And so many pieces no page has: at this point the reading stops. A book of a thousand pages has some ten thousand.
pub const MOST: usize = 1_000_000;
const VOID: [&str; 14] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];

/// The name without its prefix: `dc:title` is a `title`.
pub fn local(n: &str) -> &str { n.rsplit(':').next().unwrap_or(n) }
fn plain(s: &str) -> String { html_escape::decode_html_entities(s).into_owned() }
fn quoted(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

impl El {
    pub fn new(name: &str) -> El { El { name: name.into(), ..El::default() } }
    pub fn with(name: &str, text: &str) -> El { El { name: name.into(), attrs: vec![], kids: vec![Node::Text(text.into())] } }
    pub fn set(mut self, k: &str, v: &str) -> El { self.put(k, v); self }
    pub fn put(&mut self, k: &str, v: &str) { match self.attrs.iter_mut().find(|a| a.0 == k) { Some(a) => a.1 = v.into(), None => self.attrs.push((k.into(), v.into())) } }
    pub fn is(&self, n: &str) -> bool { local(&self.name).eq_ignore_ascii_case(n) }
    pub fn attr(&self, k: &str) -> Option<&str> { self.attrs.iter().find(|a| local(&a.0).eq_ignore_ascii_case(k)).map(|a| a.1.as_str()) }
    pub fn els(&self) -> impl Iterator<Item = &El> { self.kids.iter().filter_map(|k| match k { Node::El(e) => Some(e), _ => None }) }
    pub fn els_mut(&mut self) -> impl Iterator<Item = &mut El> { self.kids.iter_mut().filter_map(|k| match k { Node::El(e) => Some(e), _ => None }) }
    /// Every element of this name, wherever it stands inside this one.
    pub fn all<'a>(&'a self, n: &str) -> Vec<&'a El> { let mut v = vec![]; self.walk(&mut |e| if e.is(n) { v.push(e) }); v }
    pub fn find(&self, n: &str) -> Option<&El> { self.els().find_map(|e| if e.is(n) { Some(e) } else { e.find(n) }) }
    pub fn find_mut(&mut self, n: &str) -> Option<&mut El> {
        for e in self.els_mut() {
            if e.is(n) { return Some(e); }
            if let Some(x) = e.find_mut(n) { return Some(x); }
        }
        None
    }
    pub fn walk<'a>(&'a self, f: &mut impl FnMut(&'a El)) { for e in self.els() { f(e); e.walk(f); } }
    pub fn text(&self) -> String { let mut s = String::new(); self.gather(&mut s); s }
    fn gather(&self, s: &mut String) { for k in &self.kids { match k { Node::Text(t) => s.push_str(t), Node::El(e) => e.gather(s), Node::Raw(_) => {} } } }
    /// What is inside, one line and no spaces around.
    pub fn said(&self) -> String { crate::text::collapse(&self.text()) }
    pub fn inside(&self) -> String { let mut s = String::new(); for k in &self.kids { write(k, &mut s); } s }
}

fn write(n: &Node, s: &mut String) {
    match n {
        Node::Text(t) => s.push_str(&t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")),
        Node::Raw(r) => s.push_str(r),
        Node::El(e) => {
            s.push('<'); s.push_str(&e.name);
            for (k, v) in &e.attrs { s.push(' '); s.push_str(k); s.push_str("=\""); s.push_str(&quoted(v)); s.push('"'); }
            // only these close themselves in every reader; an empty <p/> read as HTML swallows what follows
            if e.kids.is_empty() && (VOID.contains(&e.name.as_str()) || e.name.contains(':') || ["item", "itemref", "reference", "rootfile", "content"].contains(&e.name.as_str())) { s.push_str("/>"); return; }
            s.push('>');
            for k in &e.kids { write(k, s); }
            s.push_str("</"); s.push_str(&e.name); s.push('>');
        }
    }
}

/// Reads bytes in the alphabet they say they are in.
pub fn decode(b: &[u8]) -> String {
    if let Some((e, n)) = encoding_rs::Encoding::for_bom(b) { return e.decode_without_bom_handling(&b[n..]).0.into_owned(); }
    let head = String::from_utf8_lossy(&b[..b.len().min(1024)]);
    let said = re!(r#"(?i)(?:encoding|charset)\s*=\s*["']?([a-z0-9_-]{2,30})"#).captures(&head).and_then(|m| encoding_rs::Encoding::for_label(m[1].as_bytes()));
    match std::str::from_utf8(b) { Ok(s) => s.into(), Err(_) => said.unwrap_or(encoding_rs::WINDOWS_1252).decode_without_bom_handling(b).0.into_owned() }
}

/// Reads a page or a document. `html`: names in small letters, elements that never close, a paragraph that ends where the next begins.
pub fn parse(s: &str, html: bool) -> El { read(s, html).0 }
/// The same, only when nothing of it was put aside: what is read this way may be written again.
pub fn parse_whole(s: &str, html: bool) -> Option<El> { Some(read(s, html)).filter(|x| x.1).map(|x| x.0) }
fn read(s: &str, html: bool) -> (El, bool) {
    let mut all = true;
    let mut open = vec![El::default()];
    fn shut(open: &mut Vec<El>) { if open.len() > 1 { let e = open.pop().unwrap(); open.last_mut().unwrap().kids.push(Node::El(e)); } }
    fn text(open: &mut [El], t: String) { if !t.is_empty() { open.last_mut().unwrap().kids.push(Node::Text(t)); } }
    let (mut at, mut n_all) = (0, 0);
    while at < s.len() && n_all < MOST {
        n_all += 1;
        let rest = &s[at..];
        let Some(n) = rest.find('<') else { text(&mut open, plain(rest)); break };
        if n > 0 { text(&mut open, plain(&rest[..n])); at += n; continue; }
        let until = |end: &str| rest.find(end).map_or(rest.len(), |i| i + end.len());
        if rest.starts_with("<!--") { let n = until("-->"); open.last_mut().unwrap().kids.push(Node::Raw(rest[..n].into())); at += n; continue; }
        if let Some(x) = rest.strip_prefix("<![CDATA[") { let n = x.find("]]>").unwrap_or(x.len()); text(&mut open, x[..n].into()); at += (9 + n + 3).min(rest.len()); continue; }
        if rest.starts_with("<?") { let n = until("?>"); open.last_mut().unwrap().kids.push(Node::Raw(rest[..n].into())); at += n; continue; }
        if rest.starts_with("<!") {
            // a declaration may hold others between square brackets
            let gt = rest.find('>').unwrap_or(rest.len());
            let n = if rest[..gt].contains('[') { rest.find("]").map_or(rest.len(), |i| i + rest[i..].find('>').map_or(rest.len() - i, |j| j + 1)) } else { until(">") };
            open.last_mut().unwrap().kids.push(Node::Raw(rest[..n].into())); at += n; continue;
        }
        let shuts = rest[1..].starts_with('/');
        let from = 1 + shuts as usize;
        let len = rest[from..].find(|c: char| !(c.is_alphanumeric() || "_:.-".contains(c))).unwrap_or(rest.len() - from);
        if len == 0 { text(&mut open, "<".into()); at += 1; continue; }
        let mut name = rest[from..from + len].to_string();
        if html { name = name.to_lowercase(); }
        if shuts {
            at += until(">");
            if let Some(i) = open.iter().rposition(|e| e.name == name).filter(|i| *i > 0) { while open.len() > i { shut(&mut open); } }
            continue;
        }
        let (attrs, end, alone) = attributes(&rest[from + len..], html);
        n_all += attrs.len();
        at += from + len + end;
        if html && ["p", "li", "dt", "dd", "tr", "td", "th", "option"].contains(&name.as_str()) && open.last().is_some_and(|e| e.name == name) { shut(&mut open); }
        let e = El { name, attrs, kids: vec![] };
        if alone || html && VOID.contains(&e.name.as_str()) { open.last_mut().unwrap().kids.push(Node::El(e)); continue; }
        if html && ["script", "style"].contains(&e.name.as_str()) {
            let (low, k) = (&s[at..], e.name.len());
            let n = low.match_indices("</").map(|x| x.0).find(|i| low.as_bytes()[i + 2..].get(..k).is_some_and(|x| x.eq_ignore_ascii_case(e.name.as_bytes()))).unwrap_or(low.len());
            let mut e = e;
            e.kids.push(Node::Raw(s[at..at + n].into()));
            open.last_mut().unwrap().kids.push(Node::El(e));
            at += n + low[n..].find('>').map_or(low.len() - n, |i| i + 1);
            continue;
        }
        if open.len() >= DEEP { shut(&mut open); all = false; }
        open.push(e);
    }
    all &= n_all < MOST;
    while open.len() > 1 { shut(&mut open); }
    (open.pop().unwrap(), all)
}
/// The attributes after a name, how long they are up to the end of the tag, and whether it closes itself.
fn attributes(s: &str, html: bool) -> (Vec<(String, String)>, usize, bool) {
    let (b, mut i, mut v, mut alone) = (s.as_bytes(), 0, vec![], false);
    while i < b.len() {
        match b[i] {
            b'>' => return (v, i + 1, alone),
            b'/' => { alone = true; i += 1; }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                alone = false;
                let n = s[i..].find(|c: char| c.is_whitespace() || "=>/".contains(c)).unwrap_or(s.len() - i).max(s[i..].chars().next().map_or(1, char::len_utf8));
                let k = if html { s[i..i + n].to_lowercase() } else { s[i..i + n].to_string() };
                i += n;
                let eq = s[i..].len() - s[i..].trim_start().len();
                let mut val = String::new();
                if s[i + eq..].starts_with('=') {
                    i += eq + 1;
                    i += s[i..].len() - s[i..].trim_start().len();
                    match s[i..].chars().next() {
                        Some(q @ ('"' | '\'')) => { let n = s[i + 1..].find(q).unwrap_or(s.len() - i - 1); val = plain(&s[i + 1..i + 1 + n]); i = (i + n + 2).min(s.len()); }
                        _ => { let n = s[i..].find(|c: char| c.is_whitespace() || c == '>').unwrap_or(s.len() - i); val = plain(&s[i..i + n]); i += n; }
                    }
                }
                if v.len() < 100 { v.push((k, val)); }
            }
        }
    }
    (v, s.len(), alone)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_wrong_is_put_aside() {
        for s in ["<", "<a", "<a b", "<a b=", "<a b='x", "</a>", "<!--", "<![CDATA[", "<?", "<!DOCTYPE x [<!ENTITY a 'b'>", "a<b>c</d>e", "<p>uno<p>due", "<è à='ù'>ò</è>", "<a =>x</a>"] { parse(s, true); parse(s, false); }
        let e = parse("<div><P CLASS=x>uno &amp; due<br>tre<p>quattro</div>cinque", true);
        assert_eq!(e.all("p").len(), 2);
        assert_eq!(e.all("p")[0].attr("class"), Some("x"));
        assert_eq!(e.text(), "uno & duetrequattrocinque");
        // an entity that a file makes up is never opened
        assert_eq!(parse("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>", false).text(), "&x;");
        // as deep as one likes: neither the memory nor the stack grows with it
        assert_eq!(parse(&"<b>".repeat(100_000), true).all("b").len(), 100_000);
        assert!(decode(b"<?xml version=\"1.0\" encoding=\"windows-1251\"?><a>\xcf</a>").contains('\u{41f}'));
    }
    #[test]
    fn what_is_written_reads_the_same() {
        let s = "<?xml version=\"1.0\"?><!-- c --><package a=\"1 &lt; 2\"><dc:title>A &amp; B</dc:title><p></p><item href=\"x\"/></package>";
        assert_eq!(parse(s, false).inside(), s);
    }
    #[test]
    fn a_page_made_to_be_slow_is_read_once() {
        // each of these took time as the square of its length: hours, for a file of this size
        let n = 1_500_000;
        assert_eq!(parse(&"<script></script>".repeat(n), true).all("script").len(), n.min(MOST));
        assert!(parse(&"<!a>".repeat(n), false).kids.len() > 1);
        assert_eq!(parse("<script>a</SCRIPT x>b", true).text(), "b");
        assert_eq!(parse("<!DOCTYPE a [<!ENTITY x 'y>z'>]>b", false).text(), "b");
        // and one made to fill the memory stops
        assert!(parse(&"<br>".repeat(MOST * 2), true).kids.len() <= MOST);
    }
}
