Pinakes Desktop 0.6.1 fixes a Linux dependency issue that can cause a crash while reading strings from a GLib variant. I applied the [upstream fix](https://github.com/gtk-rs/gtk-rs-core/pull/1343) for [RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html) to the GLib bindings required by GTK 3 and added a regression test for Linux.

The Windows updater now omits its unused ZIP reader. The signed installers are delivered directly as MSI and EXE files.

**Updating from 0.6.0.** Open Settings, check for updates, then choose Install and restart. Pinakes verifies the download and backs up the library database before installation. If you have an older version, download the installer for your system.

This release keeps the same library format and features as 0.6.0. No data migration is needed when updating from 0.6.0.
