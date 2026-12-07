

## Browser boundaries

- Keep tab ordering, selection, and restorable session state in
  `browser-core`. Each engine owns its page history and reports changes.
- Keep native platform handles, engine subprocesses, and frame buffers
  inside the relevant adapter. Preserve Chromium's process sandbox.

## Dependencies

- Build and test with the published `sid-harness` crate from crates.io. Keep
  its Cargo resolution pinned to the registry in `Cargo.lock`.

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
