# SID — GPUI and Chromium feasibility probe

A small native window built with [GPUI 0.2.2](https://crates.io/crates/gpui) (the GPU UI toolkit from Zed). It has tabs, an address bar, back / forward / reload, and a suggestion list drawn by GPUI.

The page area is **not Chromium**. This build does not link CEF. The page is a scrolling color field copied into GPUI as a normal image, which is the pixel path GPUI 0.2.2 can actually take from an outside producer. A button can also place a plain macOS view inside the window so the stacking order can be seen.

## What you need

- Rust 1.96 or newer (`rustc 1.96.0` was used here)
- macOS with Xcode, so GPUI can compile its Metal shaders
- Windows and Linux are in the source as far as GPUI itself goes. The native-view probe only creates a view on macOS.

## Build and run

```bash
cargo test
cargo run --release
```

| Command | What it does |
| --- | --- |
| `cargo run --release` | Opens the window and leaves it open |
| `cargo run --release -- --child` | Starts with the blue native strip turned on |
| `cargo run --release -- --bench` | Animates for 4 seconds, resizes twice, writes `bench-results.json`, then quits |

Keys: Command-L focuses the address bar, Enter navigates, Escape closes suggestions, Command-Left / Command-Right go back and forward, Command-R reloads, Command-Shift-C toggles the native strip.

The address bar uses GPUI's input handler, so typing, selection, copy and paste, and IME composition go through the same API as GPUI's own text example.

## Read next

- [Feasibility report](docs/FEASIBILITY.md) — what the GPUI 0.2.2 source actually does, the measured run, and the recommendation
- [bench-results.json](docs/bench-results.json) — the numbers from the release run on this machine
