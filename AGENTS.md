

## Browser boundaries

- Keep tab ordering, selection, and restorable session state in
  `browser-core`. Each engine owns its page history and reports changes.
- Keep native platform handles, engine subprocesses, and frame buffers
  inside the relevant adapter. Preserve Chromium's process sandbox.
- Keep the original feasibility probe in its example target.
