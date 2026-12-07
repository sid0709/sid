# File size

Always applied; mirrors AGENTS.md and .cursor/rules/policy.mdc.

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
