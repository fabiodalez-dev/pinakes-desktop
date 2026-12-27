# GLib bindings for GTK 3

The GTK 3 dependency of Tauri requires glib 0.18. I used the crates.io archive for glib 0.18.5 (SHA-256 `233daaf6e83ae6a12a52055f568f9d7cf4671dabb78ff9560ab6da230ce00ee5`), excluding generated VCS metadata. The MIT license and copyright notice are included.

The only source change is the two-line [upstream fix for VariantStrIter](https://github.com/gtk-rs/gtk-rs-core/pull/1343) in `src/variant_iter.rs`. The output pointer is mutable when passed to GLib. See [RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html).

To check the dependency on Linux, run `cargo tree --locked -i glib` and `cargo test --locked -p pinakes-desktop --test glib_variant`. Remove the patch and this copy once the GTK stack resolves to a fixed upstream release. Update the test dependency at the same time.
