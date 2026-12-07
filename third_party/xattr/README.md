# xattr 0.2.3, patched for Linux

This is `xattr` 0.2.3 from crates.io (MIT or Apache-2.0, by Steven Allen; see the two license files) with one change in
`src/sys/mod.rs`: `ENOATTR` is `libc::ENODATA` on Linux and Android.

Why: `libc` 0.2.191 no longer defines `ENOATTR` for Linux, and `xattr` 0.2.3 (a dependency of GPUI through
`gpui_http_client` and `zed-async-tar`) used it there, so nothing that depends on GPUI compiled on Linux. The root
`Cargo.toml` replaces the crate with this folder (`[patch.crates-io]`).

Remove this folder and the patch line when GPUI moves to an `xattr` that does not need it (1.x).
