# Stream S1: accounts, end-to-end encrypted sync, send-tab

[← Progress](../progress.md)

Written 2026-12-06. Two halves that were designed together: the service in `/Users/robin/Desktop/Utils/sid-server` (`crates/server`, binary `sid-server`) and the client library in this repository (`crates/account`, package `account`). The service and the library speak the protocol in `sid-server/docs/protocol.md`; the threat model is `sid-server/docs/security.md`; operation is `sid-server/docs/deploy.md`. **No app screen exists yet for any of this** (Settings > Account, the send-tab menu item and the "Tabs from your other devices" list come from the streams that build on the library), so the gaps are not closed for the person using Sid, only for the machinery behind them.

| id | name | status | what changed and how | what is left |
|---|---|---|---|---|
| `f:sync-account` | Sync bookmarks, history, tabs, passwords across devices | partial (not run) | Accounts (email and password, recovery key, password change, devices, sign out everywhere, account deletion and export, optional email verification), sessions (15-minute access tokens, rotating refresh tokens with reuse detection) and sync of ten collections (`bookmarks`, `history`, `passwords`, `autofill`, `settings`, `tabs`, `extensions`, `reading_list`, plus `collections` and `annotations` reserved) with last-writer-wins, tombstones, quota, event stream and long-poll. The library: `Account`, `SyncEngine` over a `SyncStore` trait, a background `SyncRunner`, typed record schemas (`account::schema`), `MemoryStore` as the reference store. 62 unit tests in the library; 38 unit, 24 HTTP and 2 SMTP tests in the service; 24 end-to-end tests (the real library against the real service in one process) | The app: a `SyncStore` over the profile's bookmark, history and vault files, the Settings page, the host-side secure storage of `SessionState`, the toolbar and menu items, Korean text, mobile wiring. Running a real service somewhere with a name and TLS |
| `f:sync-e2ee` | Sync end-to-end encrypted by default | partial (not run) | Always on, no passphrase to choose: Argon2id (64 MiB, 3 passes) from the password gives the keys; a random account key encrypts every record with XChaCha20-Poly1305, bound to account, collection, record id, schema, time and deletion flag; the server holds ciphertext, sizes and times only. Recovery key shown once; a lost password plus a lost recovery key means lost data | Show the recovery key and make the person confirm it; the host stores `SessionState` in the platform's secure store |
| `f:sync-send_tab` | Send a tab or file to another device | partial (not run) | `Account::send_tab`, `poll_inbox`, `ack_tab`: a sealed box (ephemeral X25519, HKDF, XChaCha20-Poly1305) to the target device's key, a tag only holders of the account key can make, device-key proofs against key substitution, 7-day inbox with limits, event-stream and long-poll delivery, a `PushProvider` trait with configuration and call site | The menu item and the receiving UI; the APNs and FCM senders (the operator's keys are needed; documented in `deploy.md`); files are not sent, only pages |

Files: `crates/account/` (new crate, added to the workspace `members` and `[workspace.dependencies]` in the root `Cargo.toml`; `Cargo.lock` gained the RustCrypto crates), this document. In the service repository: `crates/server`, `docs/protocol.md`, `docs/security.md`, `docs/deploy.md`, `deploy/core/`, `interop/`, `README.md`.

## Results

- `cargo test -p account --offline`: 62 unit tests and the crate-level doctest pass; `cargo clippy -p account --all-targets -- -D warnings` clean; `rustdoc` clean. `account` has no CEF, GPUI or UniFFI dependency and `#![forbid(unsafe_code)]`.
- Known-answer tests: Argon2id (the reference implementation's vector), XChaCha20-Poly1305 (draft-irtf-cfrg-xchacha), X25519 (RFC 7748), HKDF (RFC 5869), HMAC (RFC 4231), Base32 (RFC 4648), and every derived key checked against an independent Python derivation.
- Compiles for `aarch64-apple-ios` and `aarch64-apple-ios-sim` with the default features (rustls over `ring`), and for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` without the `ureq` feature. The Windows build with `ureq` needs MSVC headers (`ring`) and was not checked; no Android target is installed, so Android was not checked (the library has no platform code besides `getrandom` and `ring`, which support it).
- Service (`/Users/robin/Desktop/Utils/sid-server`): `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` clean for the parts of S1 (`token` and `server`); S2's crates live there too. `cargo test --manifest-path interop/Cargo.toml`: 24 end-to-end tests, among them a random-edit test on three devices over twelve seeds that must end exactly where last-writer-wins says.
- The binary was run on this Mac (`keygen`, serve, `/healthz`, `/v1/info`, `backup`, SIGTERM with a clean stop, JSON logs with no addresses or ids). The Docker image was not built and Caddy was not run (no point without a name and a certificate); `docker compose config` accepts `compose.yml`.

## What the later streams need to know

- **The seam is `SyncStore`** (`account::sync`): `cursor/set_cursor`, `changes_since(collection, after, limit)`, `local_versions`, `apply`, `mark_all_changed`, optional `synced_ids`. `account::sync::MemoryStore` is a working model; read its tests for the contract. A local edit gets a change number above all earlier ones; `apply` is not an edit; deletions stay as tombstones until pushed.
- **Ids.** `Account::record_ids()` gives `keyed(collection, natural_key)` (history: the address; passwords: origin and user name; settings: the setting's name; extensions: the extension id; reading list: the address) so two devices that never met agree on a record, and `random()` for bookmarks and autofill addresses. `Bookmark` in `browser-core` has no ids and is a tree: the store must keep an id for each bookmark and folder and map the tree to `BookmarkRecord { parent, position }` (`first_merge_key` helps with the first sync of a device that already has bookmarks). `tabs` has one record per device, whose id is the device's own id; `schema::remote_devices` joins the synced tabs with the device list.
- **Settings.** `schema::SYNCED_SETTINGS` is an allow-list (and `is_synced_setting` a second guard against secret-looking names). Add a key there only when it is the same on every device; proxies, paths, keys, agent credentials and site permissions stay local. The new fingerprint seed of stream P must never sync (each device makes its own).
- **Session state.** The library never stores secrets: `AccountConfig::on_state` is called with a new `SessionState` after every refresh (the refresh token rotates, so a state not saved is a session lost) and with `None` when the server signed the device out. Store it in the Keychain, Credential Manager, Secret Service or Android Keystore. `SessionState` zeroizes on drop and prints `[redacted]`.
- **Threads.** Everything blocks. Key derivation takes about a second on a phone; run `register`, `login`, `recover`, `change_password` off the interface thread. `SyncRunner::spawn` runs sync and the event stream on two threads and takes `poke(collection)` for local changes; the host also calls `poll_inbox` when it sees a `ServerEvent::Inbox`.
- **Errors.** `Error::kind()` gives a small `ErrorKind` (invalid credentials, locked with `retry_after`, rate limited, email taken, registration closed, quota exceeded, signed out, email unverified, offline, clock skew, ...) to choose the message by; `Error::is_transient()` says whether to try again later.
- **Not signed in** is `Error::SignedOut` everywhere, and the listener got `None`.
- A `register` whose answer was lost leaves an account whose recovery key the person never saw: sign in, then `rotate_recovery_key(password)` and show the new key.
- Someone else has already started on this: `crates/desktop/src/app/account*` uses `Account::{register, login, recover, resume, logout, sign_out_everywhere, change_password, remove_device, devices}` and implements `SyncStore`. The library's API was kept stable for them; later changes are additions only.

## Decisions taken without being able to ask

1. **New RustCrypto generation** (argon2 0.6, chacha20poly1305 0.11, hkdf and hmac 0.13, sha2 0.11, x25519-dalek 3): all stable on crates.io today; one `digest` version across the new code. `ed25519-dalek 2` in `sid-token` keeps its own.
2. **The interop tests live in a separate workspace** (`sid-server/interop`, path dependency on `../../sid/crates/account`), so the service builds and ships from its own repository without this one. `cargo test --workspace` in the service repository does not run them; the command is in its README.
3. **Passwords are normalized to NFKC** before the key derivation, so that a macOS keyboard and a Windows one agree on Korean text (a test composes and decomposes Hangul). The reference app used NFC; NFKC also folds full-width forms.
4. **Records bind the write time and the deletion flag into the ciphertext** (AAD `sid-rec-v2`), beyond what the brief listed (account, collection, id, schema), and **deletions are sealed with the account key**. Cost: a tombstone is 105 bytes instead of none; gain: a hostile server cannot delete a record on a device, nor give an old version a newer time. The server therefore cannot write tombstones itself, so when a device is removed it deletes the device's `tabs` row, and the other devices drop it when they see the id gone from the device list.
5. **Keyed record ids** (HMAC of the natural key, 128 bits) for history, passwords, settings, extensions and the reading list, random ids for the rest. The brief said "client-made random"; two devices could otherwise never agree on one history entry.
6. **Device-key proofs**: each device's public key carries an HMAC made with the account key (set right after sign-in), and send-tab refuses a target without a valid proof, so a hostile server cannot swap keys to read sent tabs. Send-tab messages also carry a tag only holders of the account key can make, so the server cannot inject one.
7. **Rollback detection**: a pull whose head is below what the device already read stops with a protocol error. A device that never read further cannot tell (said plainly in `security.md`). After restoring a backup the operator bumps `heads.epoch` (documented in `deploy.md`, tested), so every device uploads what the backup lacks.
8. **Refresh-token leeway of 10 seconds** (configurable, 0 is strict): a client that lost the answer to its own refresh can retry without being taken for a thief. Reuse after that removes the device (its access token stops at once).
9. **Lock-outs in memory**, not in the database: five wrong passwords in a row lock an email (also an unknown one, so a lock reveals nothing) for 2, 4, 8 ... seconds up to 15 minutes. They reset on restart. One service instance is assumed.
10. **Sign-up answers `email_taken`.** Hiding it needs a mail round-trip for every sign-up; the limit is 5 an hour per address. Said in `security.md`.
11. **Plain SMTP to a remote host is refused at start** (the password would travel in the clear); the EHLO name is the public host, not the machine's.
12. **Push**: the trait, per-device tokens, configuration and the call site exist; the APNs and FCM senders are stubs that log a line, because they need keys the operator holds. The wake-up carries no content.
13. **Not offered**: rotating the account key (so removing a device does not take the key from it), second factors, signed heads against a fork, files in send-tab. All named in `security.md`.
14. **Minimum password length 8 characters** in the library (new passwords only); strength beyond that is the person's.

## Manual checks for the owner's run (after the app screens exist)

1. On a machine with Rust: `cd sid-server && cargo test --workspace && cargo test --manifest-path interop/Cargo.toml` (needs `../sid`).
2. Start a local service: `cargo run -p sid-server -- keygen`, then `SID_TOKEN_SEED=... cargo run -p sid-server`, then `curl localhost:8787/healthz`.
3. Point two Sids (Mac and iPhone) at it (`http://localhost` works only on the same machine; for a phone use a real name with TLS, `deploy/core`). Register on the Mac, write the recovery key down, sign in on the iPhone with the password only.
4. Add a bookmark, visit a page, save a password on the Mac: they appear on the iPhone within a few seconds (event stream) and after a restart.
5. Send a tab from the Mac to the iPhone: it arrives; send to a device that is closed: it shows at next launch; a page that is not `http(s)` cannot be sent.
6. Change the password on the Mac: the iPhone is signed out and signs in with the new one; the data is still there.
7. "I forgot my password": recover with the recovery key on a third device; the old password stops working; the data is there.
8. Remove the iPhone from the device list on the Mac: it is signed out at once and its open tabs leave the list.
9. Turn the network off, edit on the Mac, turn it on: the edit goes up once; edit the same bookmark on both while apart: the later one wins on both.
10. Run `deploy/core/backup.sh` and restore it into a test volume; check `docs/deploy.md` section 8 (the epoch step).
11. Build the Docker image on a machine with a daemon and open the service behind Caddy with a real name; look at the response headers (`Strict-Transport-Security`, `Cache-Control: no-store`).
12. Turn on `SID_EMAIL_VERIFICATION=required` with a real SMTP account: the mail arrives, its link opens a page with a button, the button confirms.

## Not verified

- Nothing here was run in the app (rule 1), and no real service was started on the internet. The Docker image build, Caddy, a real SMTP provider, APNs, FCM, Windows and Android builds of the library with `ureq`, high load, and behaviour with the clocks of real phones were not exercised.
- The Windows and Linux builds of the service (the SQLite and SMTP dependencies compile C code or use TLS libraries) were not tried.
- The mobile-bridge seam (`crates/mobile-bridge/src/sync.rs`, `SyncProvider`) was not changed: an adapter over `Account::devices`, `schema::remote_devices` and `Account::send_tab` is a few lines for the stream that builds the mobile screens.

## Open questions

1. Where will the service run, and under which name? The app needs a default server address (Settings > Account is empty until then); `AccountConfig::server` takes it.
2. Should sign-up need email verification from day one (`required`)? The default here is `off` for development.
3. Do you want the account key to be rotatable (re-encrypting everything) before a public release? It is the one thing that makes "remove a stolen device" cut it off the data for good.
