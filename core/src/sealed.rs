//! Copies that only who knows a passphrase can read, for the folders that others read too.
//!
//! The file is the open format of age (age-encryption.org/v1) with one `scrypt` recipient, as `age -p` writes it:
//! `age -d copia.zip.age > copia.zip` opens it without this program. It is written and read a piece at a time, never whole
//! in memory, and nothing of it is believed before its last piece has been read: a file cut short has no last piece.
use crate::{Error, Res};
use age::secrecy::SecretString;
use serde_json::json;
use std::io::{BufRead, Read, Write};
use unicode_normalization::UnicodeNormalization;

/// How every such file begins.
const FIRST: &[u8] = b"age-encryption.org/v1\n";
/// What the name of such a copy ends with.
pub const END: &str = ".age";
/// The work asked for each try of a passphrase, 2^18 rounds of scrypt: the one of the `age` tool, about a second.
const WORK: u8 = 18;
/// The most that is done for a file sealed elsewhere: more than this is somebody keeping the computer busy.
const MOST: u8 = 22;
/// A passphrase shorter than this is found by trying.
pub const SHORTEST: usize = 8;

/// Whether what begins with these bytes is a sealed file.
pub fn is(first: &[u8]) -> bool { first.starts_with(FIRST) }
/// The same of a file on the disk.
pub fn is_file(p: &std::path::Path) -> Res<bool> {
    let mut first = vec![];
    std::fs::File::open(p)?.take(FIRST.len() as u64).read_to_end(&mut first)?;
    Ok(is(&first))
}

pub(crate) fn missing() -> Error { Error::new(422, "Questa copia è cifrata: serve la sua parola.").with(json!({ "parola": "manca" })) }
/// Whether an error is the passphrase that is missing or wrong: the copy itself has not been judged yet.
pub fn asks(e: &Error) -> bool { e.data["parola"].is_string() }
fn wrong() -> Error { Error::new(422, "La parola non è quella giusta.").with(json!({ "parola": "errata" })) }
fn damaged(d: impl std::fmt::Display) -> Error { Error::new(422, "La copia cifrata è danneggiata o incompleta.").with(json!({ "detail": d.to_string() })) }

/// The passphrase as it is given to scrypt: the letters as they were typed, each accent in its one composed form, so that
/// two keyboards that write «è» differently give the same one. Spaces are letters like the others.
fn secret(word: &str) -> SecretString { SecretString::from(word.nfc().collect::<String>()) }
/// Whether a passphrase may seal a copy.
pub fn good(word: &str) -> Res<()> {
    if word.nfc().count() < SHORTEST { return Err(Error::new(422, "La parola deve avere almeno 8 caratteri.").with(json!({ "field": "parola" }))); }
    Ok(())
}

/// Seals what `from` gives into `to`, a piece at a time. Gives `to` back when the last piece is written.
pub fn seal<W: Write>(from: &mut impl Read, to: W, word: &str) -> Res<W> {
    good(word)?;
    let mut who = age::scrypt::Recipient::new(secret(word));
    who.set_work_factor(WORK);
    let sealer = age::Encryptor::with_recipients(std::iter::once(&who as &dyn age::Recipient)).map_err(|e| Error::new(500, "Errore imprevisto. I dettagli sono nel registro, nella cartella dei dati.").with(json!({ "detail": e.to_string() })))?;
    let mut out = sealer.wrap_output(to)?;
    std::io::copy(from, &mut out)?;
    Ok(out.finish()?)
}

/// Opens a sealed file into `to` and says how many bytes it held. A wrong passphrase and a damaged file are two answers, as
/// far as the format tells them apart: a letter changed in the few lines that hold the key looks like a wrong passphrase.
/// What reaches `to` before an error is not to be used: the caller writes to a file of its own and throws it away.
pub fn open(from: impl BufRead, to: &mut impl Write, word: &str) -> Res<u64> {
    use age::DecryptError as E;
    let file = age::Decryptor::new_buffered(from).map_err(damaged)?;
    // sealed for a key and not for a passphrase: not one of ours
    if !file.is_scrypt() { return Err(Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.")); }
    if word.is_empty() { return Err(missing()); }
    let mut who = age::scrypt::Identity::new(secret(word));
    who.set_max_work_factor(MOST);
    let mut plain = match file.decrypt(std::iter::once(&who as &dyn age::Identity)) {
        Ok(r) => r,
        Err(E::DecryptionFailed | E::KeyDecryptionFailed | E::NoMatchingKeys) => return Err(wrong()),
        Err(e) => return Err(damaged(e)),
    };
    // what cannot be read is the file's fault, what cannot be written is the disk's
    let (mut piece, mut n) = (vec![0; 64 * 1024], 0u64);
    loop {
        let got = match plain.read(&mut piece) { Ok(0) => break, Ok(g) => g, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(e) => return Err(damaged(e)) };
        to.write_all(&piece[..got])?;
        n += got as u64;
    }
    Ok(n)
}
