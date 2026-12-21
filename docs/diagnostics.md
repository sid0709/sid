# Diagnostics: Sid's record of what went wrong

On 2026-12-20 Sid's window vanished while the agent filled a sign-up form. Sid kept running and
its icon stayed in the Dock, so the person took it for a crash. Nothing of Sid's said what
happened: `diagnostics.log` had been made anew at the launch before and stopped after 600 lines,
there was no record of the windows, and nothing watched the main thread. The cause was found
only in the window server's own log, which macOS keeps for a few hours (see "The case that
started this" below).

Sid now keeps a record of its own (2.1.0 to 2.4.0), and Help > Report a Problem gathers it into
one zip.

## Where it is

Sid's data folder on the Mac is `~/Library/Application Support/SID` (`SID_DATA_DIR` moves it).

| File | What it holds |
|---|---|
| `chromium/diagnostics.log` | Sid's own log of this launch (`engine-cef`, `diagnostics/`). |
| `chromium/diagnostics.1.log` … `.5.log` | The launches before, newest first, and the earlier part of a launch whose log passed 4 MB. |
| `chromium/debug.log`, `debug.1.log` … `.3.log` | Chromium's log of this launch and of the three before. |
| `chromium/pending/*.dmp` | Crash dumps written by crashpad (`docs/crash-reports.md`). |
| `panic.log` | Rust panics, and where each quit was asked for. |
| `runs/<start>-<id>/` | The agent's runs: per page a `timeline.txt`, `diagnostics.jsonl`, `stalls.jsonl` and the rest. |

**Help > Report a Problem** (도움말 > 문제 신고…) copies the logs, the crash dumps of the last 14
days, the last three agent runs and a description of the system and the windows into
`~/Downloads/Sid Report <date> <time>.zip`, and shows it in Finder. Nothing is sent. The agent's
task, the model's input and output, page maps, screenshots, profiles and vaults stay out
(`crates/desktop/src/app/report/collect.rs`; its `README.txt` says the same to the person).

## Reading diagnostics.log

```
Sid 2.4.0 diagnostics, process 39492, 2026-12-20 14:09:39.402 local time (UTC-06:00)
22:08:58.096 +28758.694 menu: a native menu opened: no title, 13 items; Sid is in front
22:08:58.212 +28758.810 window: window 0x2d6e (GPUIWindow) is shown by AppKit but is in no Space, so no screen shows it (after an occlusion change)
22:08:58.213 +28758.811 window: | screen 37D8832A: Space 4 in front, Spaces 4, 5
```

The first line says which Sid wrote the file, its process and its start in local time with the
zone. Each line after it starts with the local time, then the seconds since launch, then the area.
A line with the area `date` marks a new day. The lines hold names, counts and states, never what a
page or a person typed.

| Area | Written by |
|---|---|
| `window` | Sid's windows (Mac): when a browser window can no longer be seen and can be again, minimized, back from the Dock, moved to another screen, closing; which window a page's window is put over or taken off; a window AppKit shows that is in no Space, with every window and screen as rows starting with `|`, and when it is in a Space again. |
| `menu` | A native menu (a page's `<select>`, a context menu, the menu bar) opening and closing, how long it was open, and when Sid was not in front, so the menu took the keyboard from the app that was. |
| `app`, `space` | Sid hidden or shown, coming to the front or leaving it, the screens changing, the Space in front changing. |
| `hang` | The watchdog (below). |
| `report` | Report a Problem. |
| `windows` | What each browser window tells Chromium's extensions: its pages and its focus. |

Window numbers are written in hexadecimal, as the window server writes them in its own log, so a
line of Sid's can be found there:

```sh
/usr/bin/log show --info --start "2026-12-20 22:08:50" --end "2026-12-20 22:09:10" \
  --predicate 'process == "WindowServer" AND category == "packages" AND eventMessage CONTAINS "2d6e"'
```

Use `/usr/bin/log`: zsh has a `log` command of its own. The window server's info-level records
last only a few hours.

## The watchdog

Sid runs Chromium's work on the main thread between its own updates (`Runtime::run`). A thread of
its own, `sid-watchdog`, times that work four times a second
(`crates/engine-cef/src/diagnostics/watchdog.rs`):

- **Chromium's work does not return.** A loop of Chromium's runs inside it, as a native menu's
  does. After 2 s a `hang` line says so, with the native menus open and how often Sid's loop ran
  inside it. After 5 s the main thread's stack is written. Every 30 s a line says it still holds,
  and a line says when it returned and after how long.
- **Sid's loop does not come back to run Chromium's work.** After 5 s the main thread's stack is
  written, unless the stack shows the main thread only waiting for macOS to wake it: App Nap holds
  back the timers of an app that is out of sight, and that is no stop.
- A Mac that slept is said once and not counted.

A stack is written innermost frame first, one `hang` line per frame:

```
#0 libsystem_kernel.dylib+0x1c20 mach_msg2_trap+0x8
#7 AppKit+0x5f8a1c -[NSMenu popUpMenuPositioningItem:atLocation:inView:]+0x1a4
#9 Chromium Embedded Framework+0x6c4a1f8 cef_string_map_size+0xab1c4
#14 SID+0x8492c0 sid_app::app::run+0x1140
```

The main thread is held for a moment while its frame records are copied, with nothing allocated
or locked meanwhile, then let go (`macos/stack.rs`; Apple silicon only). Sid's own frames carry
their Rust names. Chromium's carry the nearest name CEF exports, which is not where the frame
is; the offset in the framework is right. With the unstripped framework of the same CEF build:

```sh
atos -arch arm64 -o "<unstripped Chromium Embedded Framework>" -l 0x0 0x6c4a1f8
```

## The case that started this

Sid 2.0.0, 2026-12-20, an agent run in the sidebar filling a sign-up form. The form is in a
cross-origin frame, which the page map did not show, so the agent clicked the form's
`<select>` fields at their points on the screen. Chromium shows a `<select>` on the Mac as a
native menu, and:

1. Each page is a window of its own, a child of Sid's browser window
   (`host/macos/chrome/window.rs`), which the window server keeps in a group of its own (space
   52 in its log). As the first menu appeared, the window server moved the menu into that group
   and, in the same call, took the browser window and the page window out of Space 4 and put
   them in none:

   ```
   7ffa3[AddWindowsToSpacesAndRemoveFromSpaces]: window 3104 joined space 52
   7ffa3[AddWindowsToSpacesAndRemoveFromSpaces]: window 30ea parted space 4
   7ffa3[AddWindowsToSpacesAndRemoveFromSpaces]: window 2d6e parted space 4
   ```

   A window in no Space is drawn on no screen. AppKit still counted both windows shown, so
   clicking Sid's Dock icon did nothing: `app.rs`'s `on_reopen` acts only when there is no
   window. They came back 3.5 minutes later, when another app's window was dragged to another
   screen, and joined Space 4 again only when Sid's window itself was dragged.
2. A native menu takes the keyboard even when another app is in front: what the person typed in
   that app went to Sid's menu meanwhile.
3. The menu's loop ran inside Chromium's work for as long as it was open, 45 seconds once, and
   the agent's clicks and page captures waited on it.

Chrome does not meet the first: a page is a view inside the browser's window there, not a
window of its own.

## Agent runs that wait or stall

An agent run's `ending.json` says `waiting`, with what for, while the run waits for the person (a page it cannot
read, a question, a check to solve), and `stalled` when nothing of the run moved for five minutes while it did not
wait: a page or a model that does not answer. A watcher of the run's own writes it, tells the person once, writes an
`agent` line to `diagnostics.log`, and says `running` again when the run moves (sid-harness, `record/ending`).
`packaging/agent_runs.py` counts both.

## Not done yet

- Crash reports stay on the Mac until `sid-crash` runs on the VPS and a release is built with its address and key
  (`docs/crash-reports.md`; sid-server's `docs/deploy-vps.md`, "Crash reports").
