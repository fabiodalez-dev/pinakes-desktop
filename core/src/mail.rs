//! One message with one file, handed to the mail server of the person. Always closed in TLS, unless the server is a program of this
//! very computer. The words the server says back are not shown: some repeat the address or the name one came in with.
use crate::{Error, Res};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::{io::{BufRead, BufReader, Read, Write}, net::{TcpStream, ToSocketAddrs}, path::Path, sync::Arc, time::Duration};

const WAIT: Duration = Duration::from_secs(60);

pub struct Account { pub server: String, pub port: u16, pub user: String, pub password: String, pub from: String }
pub struct Letter<'a> { pub to: &'a str, pub subject: &'a str, pub name: &'a str, pub mime: &'a str, pub file: &'a Path }

/// An address with nothing in it that could add a line or a second reader to the message.
pub fn address(s: &str) -> bool { s.len() <= 254 && re!(r"\A[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]{1,64}@[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?)+\z").is_match(s) }
pub fn host(s: &str) -> bool { s.len() <= 253 && re!(r"\A[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?\z").is_match(s) }
/// What goes before the server's own limit is looked at: a file grows by a third and a little on the way.
fn grown(n: u64) -> u64 { n.div_ceil(57) * 78 + 4096 }

trait Line: Read + Write {}
impl<T: Read + Write> Line for T {}
struct Talk { s: BufReader<Box<dyn Line>> }
impl Talk {
    fn hear(&mut self) -> Res<(u16, Vec<String>)> {
        let mut all = vec![];
        loop {
            let mut l = vec![];
            let n = self.s.by_ref().take(2048).read_until(b'\n', &mut l).map_err(|_| mute())?;
            let l = String::from_utf8_lossy(&l).trim_end().to_string();
            let code = l.get(..3).and_then(|c| c.parse().ok()).filter(|_| n > 0 && all.len() < 100).ok_or_else(mute)?;
            let more = l.as_bytes().get(3) == Some(&b'-');
            all.push(l.get(4..).unwrap_or("").to_uppercase());
            if !more { return Ok((code, all)); }
        }
    }
    fn tell(&mut self, s: &str) -> Res<(u16, Vec<String>)> {
        let w = self.s.get_mut();
        w.write_all(format!("{s}\r\n").as_bytes()).and_then(|()| w.flush()).map_err(|_| mute())?;
        self.hear()
    }
    fn hello(&mut self) -> Res<Vec<String>> { match self.tell("EHLO [127.0.0.1]")? { (250, l) => Ok(l), _ => Err(mute()) } }
}
fn mute() -> Error { Error::new(502, "Il server della posta non risponde.") }
// the same cipher library the catalogues are read with: another one would be built only for this
#[allow(deprecated)]
fn closed(s: TcpStream, host: &str) -> Res<Box<dyn Line>> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let bad = || Error::new(502, "La connessione con il server della posta non è sicura: il messaggio non è stato inviato.");
    let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().map_err(|_| bad())?.with_root_certificates(roots).with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| bad())?;
    let mut s = rustls::StreamOwned::new(rustls::ClientConnection::new(Arc::new(c), name).map_err(|_| bad())?, s);
    // the certificate is looked at now, before a word is said
    while s.conn.is_handshaking() { s.conn.complete_io(&mut s.sock).map_err(|_| bad())?; }
    Ok(Box::new(s))
}
/// Comes in with the name and the password. Gives how large a message may be, when the server says it.
fn enter(b: &Account) -> Res<(Talk, Option<u64>)> {
    let at = (b.server.as_str(), b.port).to_socket_addrs().map_err(|_| Error::new(502, "Il server della posta non è stato trovato."))?.collect::<Vec<_>>();
    let s = at.iter().find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(15)).ok()).ok_or_else(mute)?;
    s.set_read_timeout(Some(WAIT))?;
    s.set_write_timeout(Some(WAIT))?;
    let here = s.peer_addr().is_ok_and(|a| a.ip().is_loopback());
    let mut t;
    let can;
    if b.port == 465 {
        t = Talk { s: BufReader::new(closed(s, &b.server)?) };
        if t.hear()?.0 != 220 { return Err(mute()); }
        can = t.hello()?;
    } else {
        t = Talk { s: BufReader::new(Box::new(s.try_clone()?)) };
        if t.hear()?.0 != 220 { return Err(mute()); }
        let open = t.hello()?;
        if open.iter().any(|l| l == "STARTTLS") {
            // what somebody on the way said in advance would be taken for the words of the server
            if t.tell("STARTTLS")?.0 != 220 || !t.s.buffer().is_empty() { return Err(mute()); }
            t = Talk { s: BufReader::new(closed(s, &b.server)?) };
            can = t.hello()?;
        } else if here { can = open; } else { return Err(Error::new(502, "La connessione con il server della posta non è sicura: il messaggio non è stato inviato.")); }
    }
    if !b.user.is_empty() {
        let ways = can.iter().find_map(|l| l.strip_prefix("AUTH ")).unwrap_or("").to_string();
        let ok = if ways.split(' ').any(|w| w == "PLAIN") { t.tell(&format!("AUTH PLAIN {}", B64.encode(format!("\0{}\0{}", b.user, b.password))))?.0 == 235 }
            else { t.tell("AUTH LOGIN")?.0 == 334 && t.tell(&B64.encode(&b.user))?.0 == 334 && t.tell(&B64.encode(&b.password))?.0 == 235 };
        if !ok { return Err(Error::new(422, "Il server della posta non accetta il nome utente o la password. Alcuni servizi richiedono una password per le app.").with(serde_json::json!({ "field": "password" }))); }
    }
    let most = can.iter().find_map(|l| l.strip_prefix("SIZE ")?.trim().parse().ok()).filter(|n| *n > 0);
    Ok((t, most))
}
/// Only knocks and comes in: nothing is sent.
pub fn test(b: &Account) -> Res<()> { let (mut t, _) = enter(b)?; let _ = t.tell("QUIT"); Ok(()) }

/// Words of any language in a line of the head, a piece at a time.
fn word(s: &str) -> String {
    let mut out: Vec<String> = vec![String::new()];
    for c in s.chars().filter(|c| !c.is_control()) { if out.last().unwrap().len() + c.len_utf8() > 42 { out.push(String::new()); } out.last_mut().unwrap().push(c); }
    out.iter().map(|p| format!("=?UTF-8?B?{}?=", B64.encode(p))).collect::<Vec<_>>().join("\r\n ")
}
fn percent(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

pub fn send(b: &Account, l: &Letter) -> Res<()> {
    let mut f = std::fs::File::open(l.file)?;
    let size = grown(f.metadata()?.len());
    let (mut t, most) = enter(b)?;
    let large = || Error::new(413, "Il file è troppo grande per il server della posta.");
    if most.is_some_and(|m| m < size) { let _ = t.tell("QUIT"); return Err(large()); }
    let no = |c: u16| if c == 552 { large() } else { Error::new(422, "Il server della posta ha rifiutato il messaggio. Verifica l’indirizzo del mittente e quello del lettore.") };
    for s in [format!("MAIL FROM:<{}>{}", b.from, most.map(|_| format!(" SIZE={size}")).unwrap_or_default()), format!("RCPT TO:<{}>", l.to)] { let c = t.tell(&s)?.0; if !(250..260).contains(&c) { return Err(no(c)); } }
    let c = t.tell("DATA")?.0;
    if c != 354 { return Err(no(c)); }
    let mut key = [0; 16];
    getrandom::fill(&mut key).map_err(|_| mute())?;
    let key: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let old: String = l.name.chars().map(|c| if c.is_ascii_alphanumeric() || " -._".contains(c) { c } else { '_' }).collect();
    let mut w = std::io::BufWriter::new(t.s.get_mut());
    (|| {
        write!(w, "From: <{}>\r\nTo: <{}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{key}@{}>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"={key}\"\r\n\r\n--={key}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--={key}\r\nContent-Type: {}\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"{old}\"; filename*=UTF-8''{}\r\n\r\n",
            b.from, l.to, word(l.subject), chrono::Local::now().to_rfc2822(), b.from.rsplit('@').next().unwrap_or("localhost"), B64.encode(l.subject).as_bytes().chunks(76).map(|c| String::from_utf8_lossy(c)).collect::<Vec<_>>().join("\r\n"), l.mime, percent(l.name))?;
        // a line at a time: a book is never whole in memory, and no line of base64 begins with a dot
        let mut buf = [0; 57 * 512];
        loop {
            let mut n = 0;
            while n < buf.len() { match f.read(&mut buf[n..])? { 0 => break, k => n += k } }
            for c in buf[..n].chunks(57) { write!(w, "{}\r\n", B64.encode(c))?; }
            if n < buf.len() { break; }
        }
        write!(w, "--={key}--\r\n.\r\n")?;
        w.flush()
    })().map_err(|_: std::io::Error| mute())?;
    drop(w);
    let c = t.hear()?.0;
    if c != 250 { return Err(no(c)); }
    let _ = t.tell("QUIT");
    Ok(())
}
