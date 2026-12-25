# gpui 0.2.2, patched for Windows

This is `gpui` 0.2.2 from crates.io (Apache-2.0, by the authors of Zed; see `LICENSE-APACHE`) with changes to
`src/platform/windows` (and the lines of `src/platform.rs` that pass one function on to Windows apps). macOS and
Linux build the same code as upstream's. The root `Cargo.toml` replaces the crate with this folder
(`[patch.crates-io]`). Its `examples`, `docs` and `tests` folders, its `Cargo.lock` and the `[[example]]`, `[[test]]`
and `[[bench]]` entries of its manifest are left out. Each change is marked `Sid:`.

- **Web pages are no longer hidden.** The composition target is under the window's child windows, not over them
  (`directx_renderer.rs`). A web page is a child window; Sid cuts it where the app draws over it.
- **The system's caption buttons in an app-drawn title bar** (`caption.rs`, new). A window with
  `appears_transparent` had no minimize, maximize or close button unless the app drew its own. Now the frame is
  extended into the client area, so DWM keeps drawing them; the renderer leaves their rectangle clear, DWM answers
  the hit test over them (hover, snap layouts) and presses on them go to the default window procedure. Without
  composition (`GPUI_DISABLE_DIRECT_COMPOSITION`) such a window keeps the system's whole title bar.
- **The client area of such a window begins at the window's top** (`events.rs`). DWM answers the hit test over its
  buttons only then (seen on Windows 11: with any margin over the client area, the buttons take no press). Maximized,
  the window hangs over its monitor's edge by its frame, so the top of the client area is not seen; the app keeps it
  clear.
- **`start_window_move` and `titlebar_double_click`** do something on Windows (`window.rs`). Sid decides which press
  moves the window, as on Linux, so the system is not told of `WindowControlArea::Drag` areas (`events.rs`): it would
  take their presses for itself, those on what lies over them among them, and move or zoom the window a second time.
- **Popups are bare** (`window.rs`). A `WindowKind::PopUp` window was an overlapped one, which keeps a frame: a white
  border round a transparent popup. It is now a `WS_POPUP` panel over other windows (`WS_EX_TOPMOST`), as on macOS,
  and one opened with `focus: false` is shown and pressed without taking the focus (`WS_EX_NOACTIVATE`, and
  `MA_NOACTIVATE` to the question a press asks: the style alone did not keep a real press from activating it).
- **A press takes the keyboard from a child window** (`events.rs`). A web page is a child window and kept the
  keyboard after a press on the address bar, so what was typed went into the page.
- **An app can outlive its last window** (`platform.rs`, `keep_running_without_windows`, the one addition an app calls;
  `src/platform.rs` passes it on under `cfg(target_os = "windows")`). Closing the last window ended the message loop
  at once, so what Sid does after its windows are gone never ran: shutting Chromium down, clearing what is to be
  cleared on exit, and starting a waiting update.
- **A bare Alt or F10 opens no menu mode** (`events.rs`). `DefWindowProcW` answered `SC_KEYMENU` with a menu loop
  that a window without a menu shows nothing of, and stayed in it until another key or press. A web page passes the
  Alt it does not use to the window from inside Chromium's work, which then did not return: Sid hung, at start with
  `activate`'s own Alt. Alt+Space still opens the system menu, and `activate` presses no Alt for a window already in
  front (`window.rs`).
- **A key is translated once** (`platform.rs`, `events.rs`). Chromium's loop, which runs inside its work on the same
  thread, translates every message it takes, and GPUI's loop translated none: the key handler called
  `TranslateMessage` for keys no shortcut used. So a key Chromium's loop took typed twice in the app's own fields,
  and one GPUI's loop took typed nothing in a web page. Now GPUI's loop translates too, the handler never does, and it
  takes the characters of a shortcut's key off the queue. As in any app that translates in its loop, a key an input
  method takes reaches the shortcuts as `VK_PROCESSKEY` (`ImmGetVirtualKey` tells which key only before
  translation), so none of them.

- **A shadow without a blur is drawn** (`shaders.hlsl`). The hairline ring round a card is one: grown by a point, not
  blurred. The shader divided by the blur, so on Windows no card had its ring, and a white one ran into a white page.
  It is drawn as the Mac's shader (`shaders.metal`) does.
- **The main thread is shared with what else runs on it** (`main_thread.rs`, new; `platform.rs`, `events.rs`).
  Chromium's work runs in a task, as a message loop of its own that takes GPUI's messages too and returns only once it
  finds neither a message nor work. The tasks that waited were all taken off the queue before the first of them ran, so
  those behind Chromium's could not run while it did; and a window was drawn at every refresh of the display, so that
  frames about as long as a refresh (240 Hz) left no moment without a message. Sid's tick, which puts the page of the tab
  in front, then waited for up to 22 seconds while the strip of tabs went on: the page of the tab before stayed. Now each
  task is taken as its turn comes, so a loop inside one runs the others, and frames take at most half of the time.

Remove this folder and the patch line when GPUI offers these itself.
