

## Browser boundaries

- Keep tab ordering, selection, and restorable session state in
  `browser-core`. Each engine owns its page history and reports changes.
- Keep native platform handles, engine subprocesses, and frame buffers
  inside the relevant adapter. Preserve Chromium's process sandbox.

## Dependencies

- Build and test with the published `sid-harness` crate from crates.io. Keep
  its Cargo resolution pinned to the registry in `Cargo.lock`.
