# The `sid` command for developers

`sid` is a command-line front end to Sid, for scripts, tests, CI jobs and AI agents. It works the way Playwright's command does, with one difference that matters: **Sid is the only browser that ever runs.** `sid` never starts Chrome or Chromium, never looks for one on your machine and never downloads one. Everything it drives is a Sid.

Two ways to use it:

| | **Launch** (a Sid of its own) | **Attach** (your own Sid) |
|---|---|---|
| Start | `sid launch` starts a new Sid for the command that asked | You already have Sid open |
| Whose data | A temporary data folder, empty, private to you; deleted when Sid quits | Your tabs, your logins |
| Permission | None to ask: you started it, nothing of yours is in it | Settings > Command Line > **Let other programs use Sid**, and Sid asks once for each program |
| For | Tests, CI, agents that need a clean browser | An assistant that helps in the browser you are using |

The page commands (`open`, `read`, `click`, …) are the same in both. [external-control.md](external-control.md) describes the Attach side and the protocol.

## Install

**macOS, Homebrew**

```sh
brew install --cask sid        # the app, and `sid` on your PATH
```

The cask links `SID.app/Contents/MacOS/SID` as `sid` (the `binary` line in [release.md](release.md)'s cask). Without Homebrew: open Sid, Settings > Command Line > **Install command…**, and pick a folder on your PATH (for example `/usr/local/bin`); it makes the link for you.

**Linux** — the `.deb`, `.rpm` and AppImage packages put `sid` on the PATH (`/usr/bin/sid`).

**Windows** — not yet: the command talks to Sid over a Unix socket, which the Windows build does not have. `sid launch` and the other page commands are macOS and Linux only for now.

Check it: `sid --version`, `sid --help`.

## Quick start

```sh
# A Sid for one command: it starts, the command runs, Sid quits, the folder goes.
sid launch -- ./run-my-tests.sh

# A Sid for your terminal: it prints how to reach it; Ctrl-C quits it.
sid launch https://example.com

# In another terminal, with the variable it printed:
export SID_DATA_DIR=/var/folders/…/sid-AbC123
sid read                      # the page's text
sid map                       # number the controls
sid click "More information"
sid shot --out page.png
sid quit                      # or Ctrl-C in the first terminal
```

## `sid launch`

```
sid launch [<address>] [options]
sid launch [<address>] [options] -- <command> [args…]
```

It starts this Sid (the executable that `sid` is), in a data folder of its own, and waits until Sid has a window with a tab. Then, by mode:

| Mode | What happens |
|---|---|
| (none) | Prints how to reach Sid and stays in the foreground. **Ctrl-C** (SIGINT/SIGTERM/SIGHUP) quits Sid and deletes the temporary folder. |
| `-- <command>` | Runs the command with the environment below, then quits Sid and deletes the folder. **The exit code is the command's** (a command killed by signal *N* gives 128+*N*). Sid's own output goes to `sid.log` in the data folder, not to your command's. |
| `--detach` | Prints how to reach Sid and exits, leaving Sid running. `sid quit` ends it. |

| Option | |
|---|---|
| `<address>` | The first tab's page. Without it, a blank tab. |
| `--cdp[=<port>]` | Turns on Chromium's DevTools protocol on `127.0.0.1` (a free port, or the one given, 1024–65535, which must be free) so Playwright, Puppeteer or Selenium can **attach** to this Sid. Off by default: anything on the machine can drive the browser through that port without a credential. |
| `--data-dir <folder>` | Use this folder, and keep it: logins, cookies and tabs stay between runs (Playwright's persistent context). It is created if missing. A folder that has a Sid in it already is refused (`running`). Never use your own Sid's folder: a launched Sid does not ask for permission. |
| `--keep` | Keep the temporary folder when Sid quits (to read `sid.log`, or the profile). |
| `--timeout <s>` | How long to wait for Sid to be ready; 60 by default. |
| `--json` | One object on standard output (below), and errors as JSON. |
| `--isolated` | Accepted, and the default: a launch is always isolated. |

The environment of the command after `--`:

| Variable | Value |
|---|---|
| `SID_DATA_DIR` | The launched Sid's data folder. **Every `sid` command in that command finds this Sid through it.** |
| `SID_CDP_URL` | `http://127.0.0.1:<port>`, with `--cdp` |
| `SID_CDP_WS` | `ws://127.0.0.1:<port>/devtools/browser/<id>`, with `--cdp` |

### What a launched Sid is

- The same app and the same engine as the Sid you use; only the data is different.
- It listens for programs from the start and asks nobody. That is safe only because it is empty: the switch is honoured only when `SID_DATA_DIR` names a folder of its own (a `SID_AUTOMATION=1` without one is ignored), so it can never open your real profile.
- It quits with the `sid launch` that started it, even if that is killed (not with `--detach`).
- It uses a throw-away credential store (`use-mock-keychain` on macOS, `password-store=basic` on Linux), so a CI machine with a locked keychain does not stop it on a dialog.
- Its windows do show; there is no headless mode yet (see Limits). On a CI machine use a session that has a display (a macOS runner's desktop session; on Linux a virtual display such as `xvfb-run`, not tried).

### `--json` output

```json
{
  "v": 1, "ok": true,
  "pid": 4242, "sid": "1.1.0",
  "data_dir": "/var/folders/…/sid-AbC123",
  "socket": "/var/folders/…/sid-AbC123/control.sock",
  "log": "/var/folders/…/sid-AbC123/sid.log",
  "temporary": true, "detached": false,
  "cdp": { "port": 51234, "url": "http://127.0.0.1:51234", "websocket": "ws://127.0.0.1:51234/devtools/browser/…" },
  "env": { "SID_DATA_DIR": "/var/folders/…/sid-AbC123", "SID_CDP_URL": "http://127.0.0.1:51234", "SID_CDP_WS": "ws://…" }
}
```

`cdp` is `null` without `--cdp`. `env` is what to export to reach this Sid.

## `sid status` and `sid quit`

`sid status [--json]` says which Sid answers: `{"sid", "pid", "automation", "data_dir", "windows", "tabs", "cdp_port"}`. `automation` is `true` for a Sid that `sid launch` started.

`sid quit [--timeout <s>]` quits a launched Sid, waits until its process is gone (30 s by default, exit 5 if not) and deletes its data folder if it was temporary. It refuses (`not_owned`, exit 1) to quit a Sid that you started yourself.

## The page commands

`open`, `tab`, `map`, `find`, `read`, `shot`, `click`, `fill`, `type`, `press`, `select`, `check`, `uncheck`, `scroll`, `back`, `forward`, `reload`, `wait`, `mcp`: see `sid --help` and [external-control.md](external-control.md). They act on the Sid that `SID_DATA_DIR` names, or on your own Sid when it is not set. An element is a number from the last `sid map`/`sid find`, a name, or a CSS selector with `--css`.

## The contract scripts can rely on

**Exit codes**

| Code | Meaning |
|---|---|
| 0 | Done |
| 1 | Failed (the message says why) |
| 2 | Usage: a flag or word `sid` does not know |
| 4 | An element or tab was not found, or the name fits several |
| 5 | Timed out (`sid wait`, `sid launch` waiting for Sid, `sid quit`) |
| 6 | No Sid to talk to: not running, or not letting programs in |

`sid launch -- <command>` returns the command's code instead, once Sid was ready. When Sid never became ready it returns 1 or 5 and does not run the command.

**`--json`.** Every command takes it. On success, one line on standard output: an object with `"v": 1` and `"ok": true` plus the command's fields. On failure, the exit code above and, on standard output:

```json
{"v":1,"ok":false,"error":{"code":4,"kind":"target","message":"…","hint":"…"}}
```

`kind` names what went wrong: `usage`, `target`, `timeout`, `sid` (no Sid to talk to), `failed`, `exited` (Sid ended before it was ready), `interrupted` (the launch was stopped while Sid started), `running` (a Sid already runs in that data folder), `command` (the command after `--` could not run), `not_owned`. Fields are only ever added to these objects within version 1; a script that ignores fields it does not know keeps working. A change that removes or renames one raises `v`.

Without `--json` the output is for people and may change.

## Recipes

**Shell / CI**

```sh
sid launch -- sh -c '
  sid open https://example.com &&
  sid wait "Example Domain" --timeout 20 &&
  sid read --json | jq -r .text
'
```

**Node** — start one Sid for the whole run, from a global setup file:

```js
import { spawn, execFileSync } from "node:child_process";
import readline from "node:readline";
const sid = spawn("sid", ["launch", "--json", "--cdp"], { stdio: ["ignore", "pipe", "inherit"] });
const first = await readline.createInterface({ input: sid.stdout })[Symbol.asyncIterator]().next();
const info = JSON.parse(first.value);
process.env.SID_DATA_DIR = info.data_dir;          // `sid …` commands now reach it
execFileSync("sid", ["open", "https://example.com"]);
// …tests…
sid.kill("SIGTERM");                                // quits Sid and deletes its folder
```

**Python**

```python
import json, os, subprocess
sid = subprocess.Popen(["sid", "launch", "--json"], stdout=subprocess.PIPE, text=True)
info = json.loads(sid.stdout.readline())
env = {**os.environ, "SID_DATA_DIR": info["data_dir"]}
subprocess.run(["sid", "open", "https://example.com"], env=env, check=True)
page = json.loads(subprocess.run(["sid", "read", "--json"], env=env, capture_output=True, text=True).stdout)
sid.terminate()   # quits Sid and deletes its folder
sid.wait()
```

**Playwright, Puppeteer, Selenium — attach, never launch.** Start Sid with `--cdp`, then connect to it. Do not call `chromium.launch()`: that starts the Chromium Playwright downloaded, which is not Sid.

```js
// sid launch --cdp -- node my-test.js     (SID_CDP_URL is set)
import { chromium } from "playwright-core";             // the library only; no browser download needed
const browser = await chromium.connectOverCDP(process.env.SID_CDP_URL);
const page = browser.contexts()[0].pages()[0];     // Sid always has a tab; context.newPage() is not supported, see webdriver.md
await page.goto("https://example.com");
```

`playwright-core` is enough: set `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1` when installing so nothing but Sid is ever on disk. Puppeteer: `puppeteer.connect({ browserURL: process.env.SID_CDP_URL })` with `puppeteer-core`. Selenium: see [webdriver.md](webdriver.md). An attached client gets what Chromium's DevTools protocol offers on Sid; commands that need the client to have launched the browser are not available, and `context.newPage()` fails with a clear message (a blank tab is Sid's Start Page, not a web page): open tabs with `sid open <address> --new-tab`, which the client sees as a `page` event. What works, and why, is in [webdriver.md](webdriver.md#what-works-when-attached).

**AI agents (MCP).** `sid mcp --config` prints the entry for an MCP client. For a clean browser per agent run, put `sid launch --detach --json` before the run, set `SID_DATA_DIR` in the MCP entry's `env`, and `sid quit` after:

```json
{ "mcpServers": { "sid": { "command": "sid", "args": ["mcp"], "env": { "SID_DATA_DIR": "/var/folders/…/sid-AbC123" } } } }
```

**GitHub Actions (macOS runner)**

```yaml
- run: brew install --cask sid
- run: sid launch --cdp -- npm test
```

## Limits (what is not here yet)

- **No headless mode.** A launched Sid opens a real window. Linux CI needs a virtual display; a hidden-window or off-screen mode is the next step.
- **No Windows** for the command (it needs a named-pipe transport).
- **No `sid install`**: the app comes from Homebrew, a package or the release page. A command that fetches the matching Sid build for CI is not built yet.
- **Not run in the real app.** Everything on this page is compiled and unit-tested (argument parsing, the environment a launch builds, readiness, shutdown escalation, exit codes, the DevTools probe, `sid quit`'s safety) with stand-ins for Sid. Nobody has yet launched a real Sid with `sid launch`; the first run may find first-run screens, prompts or timing that the tests cannot show.
- The Chromium switch for a throw-away credential store covers Chromium's own use of the Keychain. Sid's own (private data, the vault) is separate code; if a launched Sid ever raises a Keychain dialog on a real run, look there.
- `sid open` opens a page in a tab group named “sid”, as for any program that opens a page in the Sid it drives.
