//! Requests to a machine the person has chosen by hand: a server at home, the library of a friend, their own account.
//! It is a road of its own, because these may be in the home network, where the catalogues never go (scrape.rs). What is
//! asked goes to that machine only: a redirect is an answer like another, never followed.
use crate::{scrape::public, Error, Res};
use serde_json::Value;
use std::{io::Read, net::IpAddr, time::Duration};
use ureq::unversioned::{resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver}, transport::{DefaultConnector, NextTimeout}};

const MAX: u64 = 16 * 1024 * 1024;

/// An address of the home, or of a private network between homes. The one a machine gives itself when it finds no network
/// is not: in the data centres it answers with the keys of the machine.
fn near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]),
        IpAddr::V6(v) => v.to_ipv4_mapped().map_or(v.is_loopback() || v.segments()[0] & 0xfe00 == 0xfc00, |m| near(m.into())),
    }
}
/// In clear only at home: on the internet a key would be read by whoever is on the way.
fn may(ip: IpAddr, clear: bool) -> bool { near(ip) || !clear && public(ip) }

/// The address used is the one checked: a name that changes its mind in the meantime gains nothing.
#[derive(Debug)]
struct Chosen(DefaultResolver);
impl Resolver for Chosen {
    fn resolve(&self, uri: &ureq::http::Uri, c: &ureq::config::Config, t: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let a = self.0.resolve(uri, c, t)?;
        if a.iter().all(|x| may(x.ip(), uri.scheme_str() != Some("https"))) { Ok(a) } else { Err(ureq::Error::HostNotFound) }
    }
}

/// What was written, as an address that can be asked: without a scheme it is the safe one. Nothing after the path is kept.
pub fn address(s: &str) -> Res<url::Url> {
    let s = crate::text::trim(s);
    let bad = || Error::new(422, "Indirizzo non valido.").with(serde_json::json!({ "field": "indirizzo" }));
    if s.is_empty() || s.len() > 500 { return Err(bad()); }
    let mut u = url::Url::parse(&if s.contains("://") { s.to_string() } else { format!("https://{s}") }).map_err(|_| bad())?;
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() || u.host().is_none() { return Err(bad()); }
    let ip = match u.host() { Some(url::Host::Ipv4(i)) => Some(IpAddr::V4(i)), Some(url::Host::Ipv6(i)) => Some(IpAddr::V6(i)), _ => None };
    if ip.is_some_and(|i| !may(i, u.scheme() == "http")) { return Err(Error::new(422, "Senza https l’indirizzo deve essere della rete di casa.").with(serde_json::json!({ "field": "indirizzo" }))); }
    u.set_query(None); u.set_fragment(None);
    Ok(u)
}

/// It did not answer: nothing else is told, because what a connection says of itself may hold the address and the key.
pub struct Silent;

pub struct Answer { pub status: u16, pub bytes: Vec<u8> }
impl Answer {
    pub fn json(&self) -> Option<Value> { serde_json::from_slice(&self.bytes).ok() }
}

/// One request.
pub fn ask(method: &str, to: &url::Url, headers: &[(&str, &str)], body: Option<&Value>) -> Result<Answer, Silent> {
    // only from the computer, also if an address that ends here is one day left open in home.rs
    if crate::readers::who().away { return Err(Silent); }
    // checked again here, whoever built it
    address(to.as_str()).map_err(|_| Silent)?;
    let c = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(12))).timeout_connect(Some(Duration::from_secs(4))).max_redirects(0).http_status_as_error(false)
        // a proxy of the system would be told what is asked at home, and with which key
        .proxy(None).user_agent(crate::scrape::UA).build();
    let web = ureq::Agent::with_parts(c, DefaultConnector::default(), Chosen(DefaultResolver::default()));
    let mut q = ureq::http::Request::builder().method(method).uri(to.as_str()).header("Accept", "application/json");
    for (k, v) in headers { q = q.header(*k, *v); }
    let mut r = match body {
        Some(b) => web.run(q.header("Content-Type", "application/json").body(b.to_string()).map_err(|_| Silent)?),
        None => web.run(q.body(()).map_err(|_| Silent)?),
    }.map_err(|_| Silent)?;
    let mut bytes = vec![];
    r.body_mut().as_reader().take(MAX + 1).read_to_end(&mut bytes).map_err(|_| Silent)?;
    if bytes.len() as u64 > MAX { return Err(Silent); }
    Ok(Answer { status: r.status().as_u16(), bytes })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_clear_only_at_home_and_never_where_a_machine_keeps_its_keys() {
        for ok in ["http://192.168.1.5:8096", "http://127.0.0.1:1", "https://example.org/a", "example.org", "http://[fd00::1]/", "http://100.100.1.1/", "http://nas.local:8096/jellyfin"] { assert!(address(ok).is_ok(), "{ok}"); }
        for no in ["", "http://8.8.8.8/", "http://169.254.169.254/latest", "https://169.254.169.254/", "https://0.0.0.0/", "http://[::ffff:8.8.8.8]/", "http://[fe80::1]/", "ftp://192.168.1.5/", "https://a:b@example.org/", "file:///etc/passwd", "javascript:alert(1)", "https://"] { assert!(address(no).is_err(), "{no}"); }
        assert_eq!(address("https://example.org/a?api_key=x#y").unwrap().as_str(), "https://example.org/a");
    }
}
