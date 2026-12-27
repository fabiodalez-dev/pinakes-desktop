//! Small versions of the covers: a page of the catalogue shows sixty of them, and the originals may weigh megabytes each.
use crate::App;
use std::path::PathBuf;

/// The endings a cover may have.
pub const KINDS: [&str; 4] = ["jpg", "png", "gif", "webp"];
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
    let open = || std::fs::File::open(&from).ok().map(std::io::BufReader::new);
    let _one = turn(open()?);
    // somebody may have made it in the meantime
    if let Ok(b) = std::fs::read(&to) { return Some(b); }
    let i = decode(open()?)?;
    if i.width() <= WIDE { return None; }
    let out = jpeg(i.resize(WIDE, WIDE * 4, image::imageops::FilterType::Triangle), 82)?;
    // kept if there is room for it, by a name nobody reads until it is whole
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = to.with_extension(format!("{}.tmp", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let kept = std::fs::create_dir_all(to.parent()?).and_then(|_| std::fs::write(&tmp, &out)).and_then(|_| std::fs::rename(&tmp, &to));
    if kept.is_err() { let _ = std::fs::remove_file(&tmp); }
    Some(out)
}

/// A cover as large as it is on paper, with its measures.
pub fn tiny(app: &App, name: &str) -> Option<(Vec<u8>, u32, u32)> { sized(app, name, 160) }
/// No wider than this, always as a JPEG.
pub fn sized(app: &App, name: &str, wide: u32) -> Option<(Vec<u8>, u32, u32)> {
    if !crate::exchange::safe_name(name) { return None; }
    let b = small(app, name).or_else(|| std::fs::read(app.dir.join("copertine").join(name)).ok())?;
    let _one = turn(std::io::Cursor::new(&b));
    let i = decode(std::io::Cursor::new(&b))?;
    let i = if i.width() > wide { i.resize(wide, wide * 3, image::imageops::FilterType::Triangle) } else { i };
    let (w, h) = (i.width(), i.height());
    Some((jpeg(i, 80)?, w, h))
}

/// What a page shows of a cover that is not in the library yet, inside its own address.
pub fn preview(b: &[u8]) -> Option<String> {
    use base64::Engine;
    let _one = turn(std::io::Cursor::new(b));
    let i = decode(std::io::Cursor::new(b))?.thumbnail(240, 480);
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpeg(i, 78)?)))
}

/// Unfolded, a large picture takes hundreds of megabytes: they wait for one another, whoever asks for them.
fn turn(from: impl std::io::BufRead + std::io::Seek) -> Option<std::sync::MutexGuard<'static, ()>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let (w, h) = image::ImageReader::new(from).with_guessed_format().ok()?.into_dimensions().ok()?;
    (w as u64 * h as u64 > 4_000_000).then(|| ONE.lock().unwrap_or_else(|p| p.into_inner()))
}

/// A picture the right way up: a telephone writes how it was held instead of turning it.
fn decode(from: impl std::io::BufRead + std::io::Seek) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut r = image::ImageReader::new(from).with_guessed_format().ok()?;
    // a small file may unfold into a picture larger than the memory
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height, most.max_alloc) = (Some(12_000), Some(12_000), Some(256 * 1024 * 1024));
    r.limits(most.clone());
    let mut d = r.into_decoder().ok()?;
    // the decoder counts only what it uses itself: the picture has to fit as well
    most.reserve(d.total_bytes()).ok()?;
    d.set_limits(most).ok()?;
    let way = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut i = image::DynamicImage::from_decoder(d).ok()?;
    i.apply_orientation(way);
    Some(i)
}

fn jpeg(i: image::DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let i = i.to_rgba8();
    // what is transparent stands on white, as on the page
    let flat = image::RgbImage::from_fn(i.width(), i.height(), |x, y| {
        let [r, g, b, a] = i.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8))
    });
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&flat).ok()?;
    Some(out)
}

/// The same picture as a PNG or as a JPEG, for a file that expects one of the two. One that already is stays as it is.
pub fn as_kind(bytes: &[u8], png: bool) -> Option<Vec<u8>> {
    if crate::scrape::image_kind(bytes)?.0 == if png { "png" } else { "jpg" } { return Some(bytes.into()); }
    let _one = turn(std::io::Cursor::new(bytes));
    let i = decode(std::io::Cursor::new(bytes))?;
    if !png { return jpeg(i, 90); }
    let mut out = std::io::Cursor::new(vec![]);
    i.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Retain the transparent background of a publisher mark, without embedded metadata.
pub fn logo(bytes: &[u8]) -> Option<Vec<u8>> {
    crate::scrape::image_kind(bytes)?;
    let _one = turn(std::io::Cursor::new(bytes));
    let image = decode(std::io::Cursor::new(bytes))?;
    let image = if image.width().max(image.height()) > 1200 { image.thumbnail(1200, 1200) } else { image };
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// A photograph as it is kept: large enough to read a dedication, light enough for a copy of the library,
/// and without what the camera adds, such as the place where it was taken.
pub fn photo(bytes: &[u8]) -> Option<Vec<u8>> {
    const LONG: u32 = 2400;
    crate::scrape::image_kind(bytes)?;
    let _one = turn(std::io::Cursor::new(bytes));
    let i = decode(std::io::Cursor::new(bytes))?;
    jpeg(if i.width().max(i.height()) > LONG { i.resize(LONG, LONG, image::imageops::FilterType::Triangle) } else { i }, 86)
}

/// A picture of an article, drawn again: no larger than a page. What is as small as a dot is there to count who reads.
pub fn figure(bytes: &[u8]) -> Option<Vec<u8>> {
    const LONG: u32 = 1200;
    crate::scrape::image_kind(bytes)?;
    let _one = turn(std::io::Cursor::new(bytes));
    let i = decode(std::io::Cursor::new(bytes))?;
    if i.width().min(i.height()) < 16 { return None; }
    jpeg(if i.width().max(i.height()) > LONG { i.resize(LONG, LONG, image::imageops::FilterType::Triangle) } else { i }, 82)
}

/// Deletes a picture and its small version.
pub fn remove(app: &App, name: &str) {
    let _ = std::fs::remove_file(app.dir.join("copertine").join(name));
    let _ = std::fs::remove_file(place(app, name));
}

/// The shades of a picture, not larger than `most` on a side: what a barcode is read from.
pub fn gray(bytes: &[u8], most: u32) -> Option<image::GrayImage> {
    let _one = turn(std::io::Cursor::new(bytes));
    let i = decode(std::io::Cursor::new(bytes))?;
    Some(if i.width().max(i.height()) > most { i.resize(most, most, image::imageops::FilterType::Triangle) } else { i }.to_luma8())
}
