#![cfg(target_os = "linux")]

use glib::{ToVariant, Variant};

// RUSTSEC-2024-0429. Both iterator directions must preserve borrowed strings.
#[test]
fn variant_strings_are_borrowed_in_both_directions() {
    let v =
        Variant::array_from_iter::<String>(["città", "中文", "العربية"].map(|s| s.to_variant()));
    let mut it = v.array_iter_str().unwrap();
    assert_eq!(it.next(), Some("città"));
    assert_eq!(it.next_back(), Some("العربية"));
    assert_eq!(it.next(), Some("中文"));
    assert_eq!(it.next_back(), None);
}
