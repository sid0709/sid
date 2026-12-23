# Diagnostics: Sid's record of what went wrong

On 2026-12-20 Sid's window vanished while the agent filled a sign-up form. Sid kept running and
its icon stayed in the Dock, so the person took it for a crash. Nothing of Sid's said what
happened: `diagnostics.log` had been made anew at the launch before and stopped after 600 lines,
there was no record of the windows, and nothing watched the main thread. The cause was found
only in the window server's own log, which macOS keeps for a few hours (see "The case that
started this" below).

Sid now keeps a record of its own (2.1.0 to 2.4.0), and Help > Report a Problem gathers it into
one zip. Since 2.5.1 to 2.5.3 it also closes the native menus a page opens for the agent, brings
back a window macOS took out of every Space, and shows its windows when its icon in the Dock is
clicked (see "What Sid does about it" below).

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
| `window` | Sid's windows (Mac): when a browser window can no longer be seen and can be again, minimized, back from the Dock, moved to another screen, closing; which window a page's window is put over or taken off; a window AppKit shows that is in no Space, with every window and screen as rows starting with `|`, each try of Sid's to bring it back, and when it is in a Space again. |
| `menu` | A native menu (a page's `<select>`, a context menu, the menu bar) opening and closing, how long it was open, when Sid was not in front, so the menu took the keyboard from the app that was, and whose it was: a program's input (the agent's) opened it, and Sid closed it at once; the person opened it; or neither came just before. |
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

On 2026-12-21 the first launch with the record (2.5.0) saw four `<select>` lists the agent opened
while Sid was behind another app, open 10.7, 3.7, 2.5 and 16.0 s, each taking the keyboard from
that app, the watchdog's stack inside `-[NSPopUpButtonCell trackMouse:inRect:ofView:untilMouseUp:]`
under Chromium's work; and one the person opened, 0.9 s. No window left its Space that time.

## What Sid does about it

- **A native menu a page opens for a program closes as it opens** (2.5.1,
  `engine-cef/src/host/macos/native_menus.rs`). A menu that begins within 2.5 s of a program's
  mouse or key event to a page (`Page::agent_request`: the agent, external control), when the
  person pressed or let go of nothing in Sid in the last second and holds no mouse button, is
  closed from inside its own loop with `cancelTrackingWithoutAnimation`, as Chromium closes a
  page's menu (`-[WebMenuRunner cancelSynchronously]`), with Chromium's fix for macOS 14. The
  dropdown keeps the focus with its value unchanged, which is what the harness tells the model a
  click on a dropdown does (sid-harness `llm/prompts/image/actions.md`: it opens no list, then
  "choose" picks the option); letters typed into a focused dropdown still pick by their first letters,
  while Enter, Space and the arrows open the list again, and it is closed again. The harness is
  not told that a menu was closed.
- **A window in no Space is brought back** (2.5.2, ways changed in 2.7.3, `host/macos/lost_windows.rs`,
  when: `diagnostics/macos/rescue.rs`). Once a window has been in no Space for 0.4 s and no native
  menu is open, its page windows come off it and it is made a child of a helper window in the
  Space in front for a moment, then taken off it; the page windows go back over it. Still in no
  Space 0.6 s later, and once Sid is in front, it is made key with AppKit's move to the active
  Space, and the keyboard goes back 0.5 s later. Two tries a window, four a minute in all. The
  ways of 2.5.2 (ordered out and in again, then in every Space for a moment) left the window of
  2026-12-21 in no Space, while each page window taken off it joined the Space in front at once:
  the window server's own log of the two tries. Neither of the new ways has met a lost window yet.
- **A click on a native dropdown opens no list** (sid-harness 9974de4, `browse/tab/dropdown.rs`).
  The agent's plain click on a `<select>` that shows one option gives it the keyboard by the page
  script, in the frame that holds it, with no mouse event, so no native menu appears; the keys that
  open the list on a Mac are refused for a focused dropdown. On 2026-12-21 a menu closed 0.1 s after
  it opened was enough for the window server to take the window out of its Space: closing it faster
  is not possible (closed inside its begin note, a test menu's loop never returned).
- **A click on Sid in the Dock shows its windows** (2.5.3, `desktop/src/app.rs`): with windows
  open it brings back any in no Space at once, then brings the browser window worked in last to
  the front, out of the Dock when it was minimized, as Chrome does. With no window it opens one,
  as before.

## The structure, and what else could be done

The cause of the first problem is the pairing of a page that is a window of its own, a child of
Sid's window, and a native menu that page opens. Sid cannot simply put the page in its window as
a view: a Chrome style page on the Mac is a window of the Views framework only (CEF: "Chrome style
is not supported with native parent on MacOS", issue 3294; `docs/chrome-runtime.md`), and Chrome
style is what runs extensions. What else could be done, none of it done yet:

| Way | What it would take | Holds against |
|---|---|---|
| The agent's own tabs in Alloy style, a view inside Sid's window, as the reference app kept them (`docs/chrome-runtime.md`, risk 6) | A style per page at its making; the run's tab made Alloy. The person's tab that the sidebar agent works in stays Chrome style | Menus of the agent's own tabs only |
| Lists drawn inside the page: `select, ::picker(select) { appearance: base-select }` in the pages the agent drives. Chromium 158 then opens the list as a popover of the page (`MenuListSelectType::PickerIsPopover`), with no native menu | A style sheet in every frame of the page, cross-origin frames too (stage 4's frame work); the dropdowns look plainer while the agent works. The agent sees the list on its screenshots and clicks it like any element | Every `<select>` the agent opens, in any tab; not context menus |
| The menu run from Sid's window instead of the page's: an engine patch to Chromium's `WebMenuRunner`, positioned from the page's rectangle in Sid's window | A CEF build, and its checks (positions, right-to-left, scaled screens) | Every `<select>`, the person's too |
| Pages as windows of their own that are not children of Sid's, kept over it by Sid | Sid moving, ordering and hiding them with its window by hand, every frame of a move | The window group the server moved; much else to get right |

Sid answers the agent's side with stage 4's work: the agent sets a dropdown's value through the
page, in any frame, without a click, so no list opens at all. The person's own clicks on a
`<select>` have not taken a window out of its Space so far; if the record shows one, the engine
patch is the way that holds for them.

## Agent runs that wait or stall

An agent run's `ending.json` says `waiting`, with what for, while the run waits for the person (a page it cannot
read, a question, a check to solve), and `stalled` when nothing of the run moved for five minutes while it did not
wait: a page or a model that does not answer. A watcher of the run's own writes it, tells the person once, writes an
`agent` line to `diagnostics.log`, and says `running` again when the run moves (sid-harness, `record/ending`).
`packaging/agent_runs.py` counts both.

## Not done yet

- Crash reports leave the Mac from the first release built with `SID_CRASH_URL` and `SID_CRASH_KEY`: `sid-crash` runs
  on the VPS since 2026-12-21 and the release runner has both (`docs/crash-reports.md`;
  `sid-server/docs/deploy-vps.md`, "Crash reports").
- The harness is not told when Sid closes a native menu for the agent; a sign of its own would need a change of the
  harness's page port.
