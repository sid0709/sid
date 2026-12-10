# WebDriver and DevTools clients

Sid's CEF 158.0.7 SDK uses Chromium `158.0.8127.108`. The matching Chrome for Testing build is `158.0.8127.107`. ChromeDriver matches `MAJOR.MINOR.BUILD`, so the patch numbers may differ. Check the [ChromeDriver version selection guide](https://developer.chrome.com/docs/chromedriver/downloads/version-selection) and the [Chrome for Testing release index](https://googlechromelabs.github.io/chrome-for-testing/) for the next CEF update.

## Stage the driver

For Windows x64, run `python3 packaging/webdriver.py win64 --output target/webdriver`. Include the resulting `webdriver` directory alongside the Sid executable when distributing a developer bundle. It includes the executable and the upstream notices. The Windows ZIP digests are pinned from the [Chocolatey package verification run](https://gist.github.com/choco-bot/736c42ccd4d61daf1b082fa87bbe60a9). For each other target, use `--print-sha256` to compute the candidate digest from the Chrome for Testing download and review it before adding it to the lock. The installer rejects platforms that lack a reviewed digest.

## Connect to Sid

For tests, `sid launch --cdp` does the following for you: it starts a Sid in a temporary data folder, picks a free loopback port and prints the DevTools address (`SID_CDP_URL`), see [cli.md](cli.md). The manual way below is for attaching to a Sid you started yourself. In both, a client **attaches**: never use `chromium.launch()` or a driver that starts its own Chrome, because that is not Sid.

Start Sid from a terminal with `SID_REMOTE_DEBUGGING_PORT=0` to let the system select an available loopback port. On macOS, for example:

```sh
SID_REMOTE_DEBUGGING_PORT=0 /Applications/SID.app/Contents/MacOS/SID
```

The terminal prints the selected port in the line `Sid: remote debugging is on at 127.0.0.1:<port>`. (Chromium prints its own `DevTools listening on ws://127.0.0.1:<other port>/…` line as well: that port belongs to Chromium's server behind Sid's bridge, see below; connect to the one Sid names. Sid does not write a `DevToolsActivePort` file.) A port from `1024` to `65535` can be set explicitly. Leave the variable unset for normal browsing. The endpoint allows other programs running on this computer to control the browser without credentials. Use a dedicated test profile and quit this Sid instance after the test.

Use the selected port in the following connection settings.

| Client | Connection |
| --- | --- |
| Selenium | Set `ChromeOptions.debugger_address = "127.0.0.1:<port>"` in Python and pass the staged driver path to `selenium.webdriver.chrome.service.Service`. |
| Playwright | `await chromium.connectOverCDP("http://127.0.0.1:<port>")` |
| Puppeteer | `await puppeteer.connect({ browserURL: "http://127.0.0.1:<port>" })` |

These clients attach to an existing Chromium session. Commands that require ChromeDriver to have launched the browser can be unavailable in an attached session. Verify attachment against a packaged Sid build before shipping the developer bundle.

## What works when attached

Sid answers on the port you asked for with a small bridge (`crates/engine-cef/src/cdp_bridge/`) in front of Chromium's own DevTools server, which listens on a loopback port of its own. The bridge passes everything on, with two changes:

- **Sid's tabs are reported as `page` targets.** Chromium types a page `other` until it is in a Chrome window's tab strip, and Sid's tabs never are: Playwright detaches from an `other` target for good (so `pages()` held nothing, or a half-initialised page whose `url()` is `''`) and Puppeteer ignores it. A tab Sid opens after the client attached (`sid open <address> --new-tab`) now arrives as a `page` event like any other. DevTools' own front-end pages stay `other`.
- **`Target.createTarget` opens a tab of Sid's** in the window you used last, and answers with that tab's page, after the client has been told about it. Chromium would have made a window of its own, which Sid then closed again.

Who may ask is as in Chromium: the `Host` header must be an address or `localhost`, and a WebSocket with an `Origin` header (a web page) is refused. The bridge listens on `127.0.0.1` only.

Checked against a packaged Sid (macOS, `playwright-core` 1.56.1, an isolated Sid started with `SID_AUTOMATION=1`): `connectOverCDP` lists the open page with its URL, `page.title()`, `page.goto`, `page._snapshotForAI()` and `page.click` work; `sid open --new-tab` while attached is a `context.on("page")` event whose page has the right URL; `Target.createTarget` with an `https` address (through `browser.newBrowserCDPSession()`) makes a tab that is a Playwright page, and `page.close()` closes it; Sid keeps its window and tabs through all of it and never quits because a client attached. The bridge's rewriting, host and origin checks, and the `createTarget` flow are covered by unit tests against a stand-in server (`cargo test -p engine-cef cdp_bridge`). Selenium and Puppeteer have not been run against it.

Not supported:

- **`context.newPage()`** (and `Target.createTarget` with a blank address) fails with "Sid's blank tab is its Start Page, which is not a web page". Sid draws its Start Page itself, so no page target exists for a program to drive. Open a tab at an address (`sid open <address> --new-tab`, or `Target.createTarget` with a URL) and use the page that appears. Contexts a client made itself (`Target.createBrowserContext`) are Chromium's, with Chromium's window.
- `PUT /json/new` still asks Chromium for a Chrome window.
- A page that Chromium makes by itself (an extension's install card) can show up as a page for a moment; Sid closes it.

`SID_CDP_RAW=1` leaves the bridge out and gives Chromium's server the port itself (the behaviour before 1.7.1), for comparing.
