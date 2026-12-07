# WebDriver and DevTools clients

Sid's CEF 158.0.7 SDK uses Chromium `158.0.8127.108`. The matching Chrome for Testing build is `158.0.8127.107`. ChromeDriver matches `MAJOR.MINOR.BUILD`, so the patch numbers may differ. Check the [ChromeDriver version selection guide](https://developer.chrome.com/docs/chromedriver/downloads/version-selection) and the [Chrome for Testing release index](https://googlechromelabs.github.io/chrome-for-testing/) for the next CEF update.

## Stage the driver

For Windows x64, run `python3 packaging/webdriver.py win64 --output target/webdriver`. Include the resulting `webdriver` directory alongside the Sid executable when distributing a developer bundle. It includes the executable and the upstream notices. The Windows ZIP digests are pinned from the [Chocolatey package verification run](https://gist.github.com/choco-bot/736c42ccd4d61daf1b082fa87bbe60a9). For each other target, use `--print-sha256` to compute the candidate digest from the Chrome for Testing download and review it before adding it to the lock. The installer rejects platforms that lack a reviewed digest.

## Connect to Sid

For tests, `sid launch --cdp` does the following for you: it starts a Sid in a temporary data folder, picks a free loopback port and prints the DevTools address (`SID_CDP_URL`), see [cli.md](cli.md). The manual way below is for attaching to a Sid you started yourself. In both, a client **attaches**: never use `chromium.launch()` or a driver that starts its own Chrome, because that is not Sid.

Start Sid from a terminal with `SID_REMOTE_DEBUGGING_PORT=0` to let Chromium select an available loopback port. On macOS, for example:

```sh
SID_REMOTE_DEBUGGING_PORT=0 /Applications/SID.app/Contents/MacOS/SID
```

The terminal prints the selected port in the DevTools listening address. The first line of `DevToolsActivePort` in the Chromium cache directory also contains the port. A port from `1024` to `65535` can be set explicitly. Leave the variable unset for normal browsing. The endpoint allows other programs running on this computer to control the browser without credentials. Use a dedicated test profile and quit this Sid instance after the test.

Use the selected port in the following connection settings.

| Client | Connection |
| --- | --- |
| Selenium | Set `ChromeOptions.debugger_address = "127.0.0.1:<port>"` in Python and pass the staged driver path to `selenium.webdriver.chrome.service.Service`. |
| Playwright | `await chromium.connectOverCDP("http://127.0.0.1:<port>")` |
| Puppeteer | `await puppeteer.connect({ browserURL: "http://127.0.0.1:<port>" })` |

These clients attach to an existing Chromium session. Commands that require ChromeDriver to have launched the browser can be unavailable in an attached session. Verify attachment against a packaged Sid build before shipping the developer bundle.
