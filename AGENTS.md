

## Browser boundaries

- Keep tab ordering, selection, and restorable session state in
  `browser-core`. Each engine owns its page history and reports changes.
- Keep native platform handles, engine subprocesses, and frame buffers
  inside the relevant adapter. Preserve Chromium's process sandbox.

## Dependencies

- `main` builds and tests with the published `sid-harness` crate from
  crates.io, pinned to the registry in `Cargo.lock`.
- While a change needs harness code that is not published yet, its branch
  builds against the sibling checkout. Add
  `sid-harness = { path = "../sid-harness" }` to the root `Cargo.toml`'s
  `[patch.crates-io]`, keep the `sid-harness` requirement at the sibling's
  version (or Cargo does not use the patch), and commit both with the change,
  so every session on the branch builds the same harness. Commit the harness
  change in `sid-harness` first, and name that commit in the app's commit
  message.
- Before the branch goes into `main`, the harness release it needs has to be on
  crates.io: `sid-harness`'s own CI publishes it when a merge into its `main`
  raises the version (that merge needs the owner's yes, which is the yes to the
  publish). Then make the requirement name it, remove the patch line and run `cargo update -p sid-harness`.
  `python3 packaging/harness_pin.py` checks this, and CI runs it on every pull
  request into `main`.

## File size

- Code files must stay at or under 500 lines. This covers Rust, Python,
  Kotlin, Swift and other source code. Markdown, JSON, TOML, lock files and
  other data or docs are exempt.
- Exempt from the limit: generated code (such as `Generated/` folders and
  UniFFI bindings) and vendored third-party source (`third_party/`). Keep
  these as upstream provides them.
- When a file passes 500 lines, split it before adding more code to it. Split
  into the smallest pieces that each still own one clear responsibility, so
  later growth has room.
- A split must not change behavior, logic or context. Move code as it is:
  do not rewrite, simplify or rename functions during the move. Re-export
  moved items from their old module path where other code uses them.
- Changing file and folder structure is allowed. Create subfolders and group
  the pieces under one module, for example `session/mod.rs` with
  `session/persist.rs` and `session/restore.rs`.
- Prove a split is behavior-neutral: it must build, and the existing tests
  must pass unchanged except for import paths.

## Versioning on commit

- Every commit that changes the product bumps Sid's version. Do it in the
  same commit, before committing, not afterwards.
- Use semver: patch for fixes, minor for features, major for breaking
  changes. If unsure, bump the patch.
- Keep these in step (see the `release: bump Sid to 1.0.0` commit):
  - `Cargo.toml`: `[workspace.package] version`, then refresh `Cargo.lock`
    with `cargo update --workspace --offline` so the registry pins stay put.
  - `apps/android/app/build.gradle.kts`: `sidVersionName` and
    `sidVersionCode` defaults (increase the code by 1).
  - `apps/ios/Common.xcconfig`: `MARKETING_VERSION` and
    `CURRENT_PROJECT_VERSION` (increase the build number).
- Skip the bump only for commits that touch docs, comments or tooling
  config alone, and say so in the commit message.
- A version that is released also gets its entry in `changelog.json` (see
  Changelog below), written in the same change that sets that version.

## Changelog

- `changelog.json` (repository root) holds Sid's release notes: one entry per
  released version, newest first, written for the people who use Sid. People
  write it, or an AI agent a person asks; nothing generates it from commits.
- Read `docs/changelog.md` before you add or change an entry. It says what to
  write, the fields, the three kinds (`new`, `improved`, `fix`) and the
  markdown the website draws. `packaging/changelog.schema.json` is the shape.
- Never write a `date`: the release tool takes it from the release tag.
- Check every edit with `python3 packaging/changelog.py check`. A release runs
  `check --release <version>`: the top entry must be the version in
  `Cargo.toml`, and every entry below it a released version (a `vX.Y.Z` tag).
- A commit that changes only `changelog.json` is a docs change: no version bump.
- Releasing is `packaging/release-mac.sh` on the owner's Mac (`docs/release.md`).
  Never run it, or push its tags, unless the owner asks for that release.

## Running the app

- Never start `SID.app` (its `Contents/MacOS/SID`) or another AppKit program
  from a sandboxed shell, such as a coding agent's default sandbox. That shell
  cannot reach the macOS window server, so AppKit aborts the program as it
  starts (in `_RegisterApplication`), and macOS shows the owner a
  "SID quit unexpectedly" report. Start it from a shell outside the sandbox,
  or ask the owner to.
