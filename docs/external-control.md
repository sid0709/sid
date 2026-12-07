# External control

Other programs on this computer can drive Sid: the `sid` command in a terminal or a script, and AI apps through `sid mcp` (Model Context Protocol). sid-browser was the model (`crates/cli`, `crates/core/src/driver`): its command words, MCP tool names, exit codes and settings wording are kept. Sid adds what sid-browser lacks: **Sid asks you before each new program**, and **every window shows a bar while a program is connected**.

Nothing here has been run yet: it is compiled and unit-tested (including a real socket round trip), not tried with the app open.

For tests, CI and agents that want a browser of their own rather than yours, see [cli.md](cli.md): `sid launch` starts a Sid in a temporary data folder that asks nobody, and `sid status` and `sid quit` belong with it.

## Turning it on

Settings > Command Line > **Let other programs use Sid** (off by default). While it is off Sid does not listen at all, and every command fails with exit code 6.

The first time a program connects, Sid comes forward and asks: **Allow “Claude” to use Sid?** with **Don't Allow**, **Allow Until Sid Quits** and **Always Allow**. The program is the app that started the connection: Sid walks up from the connecting process past its own `sid` binary and any shell to the first app bundle (Claude, Cursor, Terminal…), or the first other program. Always-allowed programs are listed on the same page with **Remove**.

While any program is connected, every window shows “Claude is using Sid.” with **Stop**, which ends the connections at once (a program allowed until Sid quits is asked again).

What a program can reach: the tabs of Sid's **regular** windows. Private and guest windows are never listed or reachable. Page requests work only on web pages (`http`, `https`), not on Sid's own pages, and `open` takes only web addresses.

## The `sid` command

`sid` is the app binary itself (Settings > Command Line > Install command). These words run a short client that never opens a window:

| Command | What it does |
|---|---|
| `sid open <address> [--new-tab]` | Opens in this session's tab, or a new one (the first time, in a tab group named “sid”) |
| `sid tab [list \| use <n> \| close [<n>]]` | The tabs of the regular windows; `use` makes one the session's and shows it |
| `sid map [--all]` | Numbers the page's controls on screen (or all) |
| `sid find <words>` | The controls and headings whose name holds the words |
| `sid read [<element>]` | The page's text, or one element's |
| `sid shot [--full] [--out file.png]` | A PNG of the page as it shows, or the whole page |
| `sid click <element> [--double \| --right]` | A trusted click in the middle of the element |
| `sid fill <element> <text> [--submit]` | Focuses the field, replaces its text, presses Enter with `--submit` |
| `sid type <text>`, `sid press <keys>` | Types where the keyboard is; presses keys such as `Enter`, `Tab`, `cmd+a` |
| `sid select <element> <choice>`, `sid check <element>`, `sid uncheck <element>` | Lists and boxes |
| `sid scroll down\|up\|top\|bottom`, `sid back`, `sid forward`, `sid reload` | |
| `sid wait [<words>] [--url <part>] [--timeout <s>]` | Waits until the page shows the words or its address holds the part |
| `sid mcp [--config]` | Serves the MCP tools on standard input and output; `--config` prints the client entry |

An element is a number from the last `map` or `find`, a name (an exact name, or the only one holding the words, else a search on the page), or a CSS selector with `--css`. Every command takes `--json` (one object, `{"v":1,"ok":true,…}`, or `{"v":1,"ok":false,"error":{"code","kind","message","hint"}}`) and `--tab <tab>`.

The session (its tab and last map) is kept in `<data>/cli/session.json`, so commands build on each other as in sid-browser.

Exit codes, as sid-browser's: 0 done, 1 failed, 2 usage, 4 element not found or ambiguous, 5 timeout, 6 Sid not running or not letting other programs use it.

## `sid mcp`

An MCP server over standard input and output (JSON-RPC 2.0, one message per line; `initialize`, `ping`, `tools/list`, `tools/call`). The client entry, also behind **Copy** on the settings page:

```json
{ "mcpServers": { "sid": { "command": "/Applications/Sid.app/Contents/MacOS/sid", "args": ["mcp"] } } }
```

Tools, named as sid-browser's: `sid_open`, `sid_tabs`, `sid_tab_use`, `sid_tab_close`, `sid_map`, `sid_find`, `sid_read`, `sid_click`, `sid_fill`, `sid_select`, `sid_check`, `sid_type`, `sid_press`, `sid_scroll`, `sid_wait`, `sid_back`, `sid_forward`, `sid_reload`, `sid_shot` (an image). Every schema is closed (`additionalProperties: false`); looking tools are marked `readOnlyHint`. The server connects to Sid at the first tool call, so Sid asks you when the app first uses it, not when the app starts.

## How it works

- **Socket:** `control.sock` in Sid's data folder (`~/Library/Application Support/SID` on the Mac, `$XDG_DATA_HOME/sid` on Linux), mode 0600. A socket no Sid answers on is a leftover and is replaced.
- **Peer:** the kernel names the peer's process and user (`LOCAL_PEERPID` and `getpeereid` on the Mac, `SO_PEERCRED` on Linux). Another user's process gets no answer at all.
- **Messages:** one JSON object per line, at most 16 MiB. The client says `{"version":1,"client":"cli"|"mcp"}`; after the person allows it Sid answers `{"ok":true,…}` or `{"error":…}`. Then `{"id","method","params"}` requests, each answered `{"id","result"}` or `{"id","error"}`.
- **App side:** a thread per connection waits for the person's answer (2 minutes) and for each request's (90 seconds); the app's poll loop asks, keeps who is connected, answers tab requests itself and hands page requests to the window holding the tab. Page requests run a script in Sid's own world of the page (`engine-cef/src/automation/control.js`) and use DevTools' trusted mouse, key and text input, as the agent does.
- **Settings:** `control.json` beside the other app settings: the switch and the always-allowed programs (name, path, date).

Code: `crates/desktop/src/control/` (protocol, server, client, identity, approvals, session, cli, mcp, tools), `crates/desktop/src/app/control.rs`, `crates/desktop/src/window/control.rs` and `control_bar.rs`.

## Not built yet

Sid never has to ask anything of a **launched** Sid (`sid launch`, [cli.md](cli.md)): it is started by the program that drives it, in a data folder of its own, with `SID_AUTOMATION=1` and `SID_DATA_DIR` set (the first is ignored without the second). Windows has no launch yet.

From sid-browser: agent runs from the command line (`sid run`, `runs`, `approve`, `reply`), flows and routines, `eval`, `upload`, `hover`, `downloads`, sessions by name, the `sid serve` HTTP API with scoped tokens, the audit log, and starting Sid in the background when it is not running. Windows and Linux builds of this are not compiled here (Windows has no Unix socket code path yet).

## Manual checks

1. With the switch off: `sid tab` exits 6 and says how to turn it on.
2. Turn it on; from Terminal run `sid open example.com`: Sid asks about Terminal; **Allow Until Sid Quits**; the page opens in a “sid” group; the bar shows while the command runs.
3. `sid map`, `sid click 1`, `sid read`, `sid shot --full --out /tmp/page.png`, `sid fill` on a search box with `--submit`.
4. Add the MCP entry to an AI app, ask it to list Sid's tabs: Sid asks about the app; **Always Allow**; the app appears under the switch; **Remove** it and ask again.
5. Open a private window: it never appears in `sid tab`.
6. **Stop** on the bar while the MCP app is connected: its next call reconnects only after asking again (if it was allowed until quit).
