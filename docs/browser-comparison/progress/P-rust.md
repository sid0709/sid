# Stream P, Rust half: Sid's side of fingerprint protection

[← Progress](../progress.md)

The gap is `f:priv-fingerprint` (`progress.md` still lists it as blocked and as something CEF cannot do; with Sid's own engine build and this half it becomes partial, not run, until the owner checks it).

Written 2026-12-06. The C++ half (the patches to CEF 158 that read the profile's `sid.identity` preference and put `--sid-identity` on each renderer) is stream P's own work in `packaging/cef-build/engine/` and `docs/engine-patches.md`. This is the Rust half: the setting, the seed, the value written for the engine, the engine check, and the Settings row.

| id | name | status | what changed and how | what is left |
|---|---|---|---|---|
| `f:priv-fingerprint` | Anti-fingerprinting protection (Settings > Privacy: Off / Standard / Strong) | partial (not run) | Settings > Privacy has a row "Fingerprint protection" after "Time zone pages see": a popup with three levels, saved per profile (`WebPreferences.fingerprint`, `fingerprint_seed`; committed by `profile/changes.rs`). The first time the level leaves Off the profile gets a 64-bit random seed (16 lowercase hex digits), kept when the level goes Off and back. The engine side registers the preferences `sid.identity` and `sid.lang` (`BrowserProcessHandler::on_register_custom_preferences`) and writes `sid.identity` (base64 of the contract's JSON) to the profile's context and to each container's whenever the level, seed or time zone changes, and when a context is first set up. A private or guest window never uses the profile's seed: it gets one made at random once per run, kept in memory. On stock CEF (this machine, and any build without Sid's patches) nothing is written and the row says "Needs Sid's own engine build. This build of Sid is not one." with no control. | Needs the patched libcef to do anything: the owner's check 1 to 4 below. The Windows lookup of `sid_engine_info` was only type-checked. |
| (helper of `f:priv-fingerprint`) | Which engine this is | partial (not run) | `engine_cef::sid_engine::{engine_info, supports, parse_info}`: finds `sid_engine_info()` in libcef at run time (macOS `dlopen(RTLD_NOLOAD)` and `dlsym` on the framework's path, Linux `dlsym(RTLD_DEFAULT)`, Windows `GetModuleHandleA` and `GetProcAddress`) and reads its JSON (`revision`, `cef`, `features`). None on stock CEF. | Same as above. |

## The contract with the C++ half

- Preferences of the request context, strings, default empty: `sid.identity` and `sid.lang`. Sid registers them for `PreferencesType::REQUEST_CONTEXT` and writes `sid.identity` only. Empty means not protected.
- `sid.identity` is standard base64 with padding of `{"v":1,"seed":"<16 hex>","level":1|2,"timezone":"<IANA or empty>","cores":<int, 0 = real>,"canvas":true,"audio":true,"fonts":bool,"voices":bool,"screen_bucket":bool}` (`browser_core::EngineIdentity`, in that field order).
- Standard (level 1): canvas and audio noise, cores = min(real, 8), fonts, voices and screen bucket off. Strong (level 2): canvas and audio noise, cores = 4 when the machine has at least 4 (else the real count), fonts, voices and screen bucket on. `timezone` is the profile's "Time zone pages see" in both.
- The patched libcef exports `const char *sid_engine_info(void)` with a static JSON text such as `{"revision":1,"cef":"158.0.7","features":["fingerprint"]}`. It has to be exported (`CEF_EXPORT`, `extern "C"`, default visibility): Chromium builds hide everything else. Sid does nothing unless `features` has `"fingerprint"`.

## Where the seed goes and does not go

- Kept in the profile file (`preferences.web.fingerprint_seed`) so that the same profile gives the same results every run.
- Not exported: `ProfileSettings::capture` removes it from every archive (profile export, the WebDAV copy). Not imported: `sanitize` puts the profile's own seed back after an import in either mode, so an archive from another tool cannot set it. The level may travel. After an import the window gives a profile that has a level and no seed one of its own (`WebPreferences::ensure_fingerprint_seed`, called in `window/settings/transfer.rs`); a profile that still has none when the engine starts (a hand-edited file) is protected with a random seed for that run, which is not saved.
- Not synced: the account's settings sync is an allow-list (`account::schema::SYNCED_SETTINGS`, and the desktop's `choices!` list) and neither field is on it. Add nothing named `fingerprint*` to it.
- Not in private windows: `Profile::use_private_defaults` clears the seed from the private window's copy of the profile, and the engine ignores the profile's seed for private contexts anyway.
- "Reset settings" puts the web preferences back to their defaults, so it turns the protection off and forgets the seed; turning it on again makes a new one.

## Results

- `cargo test -p browser-core --lib --offline`: 288 pass, 12 of them new for this (level table, seed rules, base64 against the RFC 4648 vectors, the JSON's field names, Off and a bad seed give none, a profile with a level and no seed makes its own once, an older profile loads as Off, the commit in `changes.rs`, the transfer leaves the seed out and never takes one in, a private window never has the profile's seed).
- `cargo test -p engine-cef --lib --offline`: 103 pass, 15 of them new (parsing of the engine's description, what is remembered and when, the value written for a profile and for a private window, when a write is made again).
- `cargo test -p desktop --lib --offline -- fingerprint korean coverage privacy settings`: the 16 new tests pass (the row for each level and for an engine that is not Sid's, the operation, the seed made once and kept, the private window, Korean for every word) and so do the page and Korean drawing tests; the one failure is `locale::coverage::every_text_has_its_korean`, which lists 7 texts of another stream's `window/settings/account_tabs.rs` (send to device) and none of this stream's. `cargo clippy` on `browser-core`, `engine-cef` and `desktop` has no finding in these files.
- `sid_engine.rs` was type-checked for `x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu` and `x86_64-unknown-linux-gnu` in a scratch crate (`work/scratch/sid_engine_check`, not part of the repository); the macOS part is the real crate. The macOS lookup was also tried against the stock 158.0.7 framework in a small probe: before it is loaded `dlopen(RTLD_NOLOAD)` answers null; after CEF's own `dlopen` (lazy, local, first) it answers a handle, `dlsym` finds `cef_api_hash` and does not find `sid_engine_info`.

## Manual checks for the owner

1. On the stock build: Settings > Privacy shows "Fingerprint protection" with the line "Needs Sid's own engine build. This build of Sid is not one." and no control. In a private window the row is not there.
2. On a build with Sid's patched CEF: the row has Off / Standard / Strong. Choose Standard, open <https://browserleaks.com/canvas> in a new tab: the canvas hash differs from the one with Off, and is the same after restarting Sid. Another profile with Standard shows another hash.
3. With Strong: `navigator.hardwareConcurrency` is 4 (or the real count on a machine with fewer), fewer fonts are found, the screen size reads as a common one. With Standard it is at most 8.
4. A private window of a profile with Standard has noise too, with a hash that differs from the profile's own windows and changes after restarting Sid.
5. Export a profile that has Standard on (Settings > Profiles; the archive is encrypted, so its text cannot be read, but the unit tests check it) and import it into another profile with Standard on: the two profiles still show different canvas hashes, and each keeps its own after a restart.
6. Change the level, then open a page that was already open: it keeps what it had; a new tab (or a restart) has the new level. The text says so.
