//! A whole copy of a large library is made and read back without holding it in memory.
//! Alone in its file: it counts what the whole process asks for.
mod common;
use common::*;
use serde_json::json;
use std::{alloc::{GlobalAlloc, Layout, System}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

static NOW: AtomicUsize = AtomicUsize::new(0);
static TOP: AtomicUsize = AtomicUsize::new(0);
struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        TOP.fetch_max(NOW.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

const TWENTY_MB: usize = 20 * 1024 * 1024;
fn peak(f: impl FnOnce()) -> usize {
    let from = NOW.load(Relaxed);
    TOP.store(from, Relaxed);
    f();
    TOP.load(Relaxed) - from
}

#[test]
fn two_thousand_covers_do_not_fill_the_memory() {
    let l = lib();
    let mut img = PNG.to_vec();
    img.resize(100_000, 7);
    {
        let c = l.0.db();
        for i in 1..=2000 {
            c.execute("INSERT INTO libri (titolo, copertina) VALUES (?1, ?2)", (format!("Libro {i}"), format!("{i}-1.png"))).unwrap();
            std::fs::write(l.1.join(format!("copertine/{i}-1.png")), &img).unwrap();
        }
    }
    let f = l.1.join("grande.zip");
    let made = peak(|| pinakes_core::exchange::backup_to(&l.0, &f).unwrap());
    assert!(std::fs::metadata(&f).unwrap().len() > 190_000_000);
    let two = lib();
    let read = peak(|| { pinakes_core::exchange::restore(&two.0, std::fs::File::open(&f).unwrap()).unwrap(); });
    assert!(made < TWENTY_MB && read < TWENTY_MB, "copy {made}, restore {read}");
    assert_eq!(two.get("/api/books")["total"], json!(2000));
    assert_eq!(two.file("/api/covers/2000"), img);
}
