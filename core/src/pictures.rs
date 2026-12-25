//! Small versions of the covers: a page of the catalogue shows sixty of them, and the originals may weigh megabytes each.
use crate::App;
use std::path::PathBuf;

/// Twice the widest cover in a list, for dense screens.
const WIDE: u32 = 480;
/// A picture as light as this is shown as it is.
const LIGHT: u64 = 60 * 1024;

fn place(app: &App, name: &str) -> PathBuf {
    app.dir.join("copertine").join("mini").join(format!("{name}.jpg"))
}

/// The picture for a list, made the first time it is asked for. None when the original serves better, or cannot be read:
/// the caller then gives the original. `name` must be a safe name.
pub fn small(app: &App, name: &str) -> Option<Vec<u8>> {
    let from = app.dir.join("copertine").join(name);
    if std::fs::metadata(&from).ok()?.len() <= LIGHT { return None; }
    let to = place(app, name);
    if let Ok(b) = std::fs::read(&to) { return Some(b); }
    let mut r = image::ImageReader::open(&from).ok()?.with_guessed_format().ok()?;
    // a small file may unfold into a picture larger than the memory
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height, most.max_alloc) = (Some(12_000), Some(12_000), Some(256 * 1024 * 1024));
    r.limits(most);
    let i = r.decode().ok()?;
    if i.width() <= WIDE { return None; }
    let i = i.resize(WIDE, WIDE * 4, image::imageops::FilterType::Triangle).to_rgba8();
    // what is transparent stands on white, as on the page
    let flat = image::RgbImage::from_fn(i.width(), i.height(), |x, y| {
        let [r, g, b, a] = i.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8))
    });
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode_image(&flat).ok()?;
    // kept if there is room for it, by a name nobody reads until it is whole
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = to.with_extension(format!("{}.tmp", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let kept = std::fs::create_dir_all(to.parent()?).and_then(|_| std::fs::write(&tmp, &out)).and_then(|_| std::fs::rename(&tmp, &to));
    if kept.is_err() { let _ = std::fs::remove_file(&tmp); }
    Some(out)
}

/// Deletes a picture and its small version.
pub fn remove(app: &App, name: &str) {
    let _ = std::fs::remove_file(app.dir.join("copertine").join(name));
    let _ = std::fs::remove_file(place(app, name));
}
