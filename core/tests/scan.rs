//! Barcodes read from pictures, drawn here as a camera would see them.
use barcoders::sym::{code128::Code128, ean13::EAN13};
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use pinakes_core::scan::read;

/// A code drawn at a point: `m` is how many points wide its thinnest bar is.
fn draw(g: &mut GrayImage, bars: &[u8], x: u32, y: u32, m: u32, tall: u32) {
    for (i, b) in bars.iter().enumerate() {
        for dx in 0..m { for dy in 0..tall { if *b == 1 { g.put_pixel(x + i as u32 * m + dx, y + dy, Luma([25])); } } }
    }
}
fn ean(s: &str) -> Vec<u8> { EAN13::new(&s[..12]).unwrap().encode() }
fn paper(w: u32, h: u32) -> GrayImage { GrayImage::from_fn(w, h, |x, y| Luma([215 + ((x * 7 + y * 13) % 23) as u8])) }
fn file(g: GrayImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    DynamicImage::ImageLuma8(g).write_to(&mut out, ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

#[test]
fn a_frame_of_the_camera_gives_its_code() {
    let mut g = paper(1280, 720);
    draw(&mut g, &ean("9788806219352"), 400, 250, 3, 160);
    assert_eq!(read(&file(image::imageops::blur(&g, 1.0)), false).unwrap(), ["9788806219352"]);
}

#[test]
fn a_label_of_ones_own_and_a_code_on_its_side_are_read() {
    let mut g = paper(900, 500);
    draw(&mut g, &Code128::new("\u{0181}LIB-12-2").unwrap().encode(), 200, 150, 3, 120);
    assert_eq!(read(&file(g.clone()), false).unwrap(), ["LIB-12-2"]);
    assert_eq!(read(&file(image::imageops::rotate90(&g)), true).unwrap(), ["LIB-12-2"]);
}

#[test]
fn every_code_of_a_photograph_is_found_from_the_top() {
    let mut g = paper(3000, 2200);
    let all = ["9788806219352", "9780141439518", "9780261103252", "9788807900389", "5099749534728"];
    for (i, c) in all.iter().enumerate() { draw(&mut g, &ean(c), if i % 2 == 0 { 300 } else { 1900 }, 150 + i as u32 * 400, 4, 200); }
    let t = std::time::Instant::now();
    assert_eq!(read(&file(g), true).unwrap(), all);
    println!("{:?}", t.elapsed());
}

#[test]
fn nothing_is_made_up() {
    assert!(read(&file(paper(1280, 720)), true).unwrap().is_empty());
    // the picture of a page full of lines
    let g = GrayImage::from_fn(1200, 900, |x, y| Luma([if (y / 9) % 3 == 0 && (x * x / 31 + y) % 5 < 3 { 30 } else { 230 }]));
    assert!(read(&file(g), true).unwrap().is_empty());
    assert_eq!(read(b"not a picture", false).unwrap_err().status, 422);
}
