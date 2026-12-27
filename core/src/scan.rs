//! Reads the barcodes in a picture: a frame of the camera, or a photograph. The picture is neither kept nor sent anywhere.
use crate::{isbn, Error, Res};
use image::GrayImage;
use rxing::{helpers, BarcodeFormat as F, DecodeHints};
use std::collections::HashSet;

/// The codes printed on books and records, and the ones people print for their shelves.
/// The shorter kinds (UPC-E, ITF, Codabar) are left out: they are found where there is no code at all.
fn hints() -> DecodeHints {
    DecodeHints { PossibleFormats: Some(HashSet::from([F::EAN_13, F::UPC_A, F::EAN_8, F::CODE_128, F::CODE_39, F::QR_CODE])), TryHarder: Some(true), ..Default::default() }
}

/// What is worth telling: a number whose check digit is right, or a code long enough not to be an accident.
fn plausible(kind: &F, s: &str) -> bool {
    match kind {
        F::EAN_13 | F::UPC_A | F::EAN_8 => isbn::normalize_ean(s).is_some() || (*kind == F::EAN_8 && s.len() == 8),
        F::QR_CODE => s.len() <= 200,
        _ => (4..=40).contains(&s.len()) && s.chars().all(|c| c.is_ascii_graphic() || c == ' '),
    }
}

/// The codes in a picture, the ones higher up first. With `many` it is searched piece by piece, which takes longer.
pub fn read(bytes: &[u8], many: bool) -> Res<Vec<String>> {
    let g = crate::pictures::gray(bytes, if many { 3200 } else { 1600 }).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
    let mut found: Vec<(u32, String)> = vec![];
    let mut keep = |i: &GrayImage, top: u32, side: bool| {
        let mut h = hints();
        let all = if many { helpers::detect_multiple_in_luma_with_hints(i.as_raw().clone(), i.width(), i.height(), &mut h).unwrap_or_default() }
            else { helpers::detect_in_luma_with_hints(i.as_raw().clone(), i.width(), i.height(), None, &mut h).into_iter().collect() };
        for r in all {
            let s = r.getText().trim().to_string();
            if !plausible(r.getBarcodeFormat(), &s) || found.iter().any(|f| f.1 == s) { continue; }
            let y = if side { 0 } else { r.getPoints().first().map_or(0, |p| p.y.max(0.0) as u32) };
            found.push((top + y, s));
        }
    };
    keep(&g, 0, false);
    if !many { return Ok(found.into_iter().map(|f| f.1).collect()); }
    // a code held upright, as on a spine
    keep(&image::imageops::rotate90(&g), 0, true);
    // in a picture of many things each code is small: a window goes over it, half a step at a time
    let (w, h) = g.dimensions();
    let (tw, th) = ((w / 2).max(200).min(w), (h / 3).max(200).min(h));
    for y in (0..=h - th).step_by((th / 2).max(1) as usize) {
        for x in (0..=w - tw).step_by((tw / 2).max(1) as usize) {
            keep(&image::imageops::crop_imm(&g, x, y, tw, th).to_image(), y, false);
        }
    }
    found.sort_by_key(|f| f.0);
    Ok(found.into_iter().map(|f| f.1).collect())
}

/// Pending barcodes stay in the local library, separate from the shared catalogue.
pub fn pending(c: &rusqlite::Connection, change: Option<&serde_json::Value>) -> Res<serde_json::Value> {
    use serde_json::json;
    let key = crate::readers::mine(c, "scansioni")?;
    let raw = crate::db::setting(c, &key)?;
    let invalid = || Error::new(422, "Valore non valido.");
    let mut codes: Vec<String> = serde_json::from_str(raw.as_deref().unwrap_or("[]")).map_err(|_| invalid())?;
    if let Some(b) = change {
        let input = b["codes"].as_array().filter(|v| !v.is_empty() && v.len() <= 5000).ok_or_else(invalid)?;
        let mut seen: HashSet<_> = codes.iter().cloned().collect();
        for v in input {
            let code = v.as_str().filter(|s| s.len() <= 80).ok_or_else(invalid)?;
            let n = isbn::typed(code).and_then(|i| isbn::variants(&i).1).or_else(|| isbn::normalize_ean(code))
                .ok_or_else(|| Error::new(422, "Formato ISBN non valido."))?;
            match b["action"].as_str() {
                Some("add") => { if seen.insert(n.clone()) { codes.push(n); } }
                Some("remove") => { seen.remove(&n); }
                _ => return Err(invalid()),
            }
        }
        codes.retain(|n| seen.contains(n));
        if codes.len() > 5000 { return Err(Error::new(413, "Sono troppi codici insieme: incollane al massimo 5000.")); }
        crate::db::set_setting(c, &key, &json!(codes).to_string())?;
    }
    Ok(json!({ "items": codes }))
}
