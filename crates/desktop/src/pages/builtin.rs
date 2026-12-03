use std::env::consts::{ARCH, OS};

use browser_core::{
    BuiltinGroup, BuiltinPage, CHROMIUM_DEBUG_PATHS, CHROMIUM_EMBEDDED_PAGES, InternalUrl,
    builtin_aliases, builtin_pages,
};

use super::{
    CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION,
    frame::{FILTER_SCRIPT, document, esc, pages_nav},
};

pub(super) fn render(
    url: &InternalUrl,
    snap: &PageSnapshot,
    request: &engine_cef::InternalRequest,
) -> (String, i32) {
    match url.host.as_str() {
        "about" => (directory(snap), 200),
        "untrusted" if CHROMIUM_EMBEDDED_PAGES.contains(&url.path.as_str()) => {
            (embedded_page(url, snap), 200)
        }
        "version" | "versions" => (version(url, snap), 200),
        "history" => (history(url, snap), 200),
        "bookmarks" => (bookmarks(url, snap), 200),
        "inspect" | "discards" => (tab_list(url, snap), 200),
        "prefs-internals" => (preferences(snap), 200),
        "extensions" | "extensions-internals" => (extensions(url, snap, &request.extensions), 200),
        "gpu" => (gpu(snap), 200),
        "system" | "components" | "sandbox" | "profile-internals" => (system(url, snap), 200),
        "downloads" | "download-internals" => (download_page(url, snap, &request.downloads), 200),
        "flags" => (flags(snap), 200),
        "credits" => (credits(snap), 200),
        "dino" => (dino(snap), 200),
        host => match builtin_pages().iter().find(|page| page.host == host) {
            Some(page) => match page.group {
                BuiltinGroup::Command => (command(page, url, snap), 200),
                BuiltinGroup::Removed => (removed(page, snap), 200),
                BuiltinGroup::Everyday | BuiltinGroup::Diagnostics | BuiltinGroup::Internal => {
                    (diagnostic(page, url, snap), 200)
                }
            },
            None => (missing(url, snap), 404),
        },
    }
}

fn finish(snap: &PageSnapshot, host: &str, title: &str, main: String) -> String {
    document(snap.light, title, &pages_nav(host), &main, FILTER_SCRIPT)
}

fn directory(snap: &PageSnapshot) -> String {
    let mut main = String::from(
        r#"<h1>Sid pages</h1>
<p class="note">Open a built-in page or search by its address. The directory includes desktop Chrome WebUI addresses, diagnostic pages, and debug commands.</p>"#,
    );
    for group in [
        BuiltinGroup::Everyday,
        BuiltinGroup::Diagnostics,
        BuiltinGroup::Internal,
        BuiltinGroup::Removed,
    ] {
        main.push_str(&format!(
            r#"<h2>{}</h2><div class="card">"#,
            esc(group.label())
        ));
        for page in builtin_pages().iter().filter(|page| page.group == group) {
            let keywords = format!(
                "{} {} {}",
                page.title.to_ascii_lowercase(),
                page.host,
                page.summary.to_ascii_lowercase()
            );
            let status = match page.host {
                "about"
                | "settings"
                | "version"
                | "versions"
                | "newtab"
                | "history"
                | "bookmarks"
                | "downloads"
                | "extensions"
                | "extensions-internals"
                | "download-internals"
                | "gpu"
                | "system"
                | "components"
                | "sandbox"
                | "profile-internals"
                | "credits"
                | "dino"
                | "inspect"
                | "discards"
                | "prefs-internals" => "Sid page",
                _ => "Reference",
            };
            main.push_str(&format!(
                r#"<a class="link-row" data-keywords="{}" href="sid://{}"><strong>{}</strong><span>sid://{} · {status} · {}</span></a>"#,
                esc(&keywords),
                esc(page.host),
                esc(page.title),
                esc(page.host),
                esc(page.summary)
            ));
        }
        main.push_str("</div>");
    }
    main.push_str(r#"<h2>Names that open another page</h2><div class="card">"#);
    for alias in builtin_aliases() {
        main.push_str(&format!(
            r#"<div class="row" data-keywords="alias {}"><div class="text"><strong>sid://{}</strong><span>Opens {}</span></div></div>"#,
            esc(alias.from),
            esc(alias.from),
            esc(alias.to)
        ));
    }
    main.push_str("</div><h2>Embedded Chrome pages</h2><div class=\"card\">");
    for host in CHROMIUM_EMBEDDED_PAGES {
        main.push_str(&format!(r#"<a class="link-row" data-keywords="embedded {host}" href="sid://untrusted/{host}"><strong>chrome-untrusted://{host}</strong></a>"#));
    }
    main.push_str("</div><h2>Debug commands</h2><p class=\"note\">Chrome can crash, hang, or quit from these addresses. Sid lists them and does not run them.</p><div class=\"card\">");
    for page in builtin_pages()
        .iter()
        .filter(|page| page.group == BuiltinGroup::Command)
    {
        main.push_str(&format!(
            r#"<div class="row" data-keywords="command {}"><div class="text"><strong>sid://{}</strong><span>{}</span></div></div>"#,
            esc(page.host),
            esc(page.host),
            esc(page.summary)
        ));
    }
    for path in CHROMIUM_DEBUG_PATHS {
        main.push_str(&format!(r#"<div class="row" data-keywords="command {path}"><div class="text"><strong>sid://{path}</strong></div></div>"#));
    }
    main.push_str("</div>");
    finish(snap, "about", "All pages", main)
}

fn embedded_page(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let host = esc(&url.path);
    let main = format!(
        r#"<h1>Embedded Chrome page</h1><p class="note"><code>chrome-untrusted://{host}</code> is an embedded frame used by Chrome’s interface.</p><p><a href="sid://about">All built-in pages</a></p>"#
    );
    finish(snap, "", "Embedded Chrome page", main)
}

fn version(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let note = if url.host == "versions" {
        "You opened sid://versions. sid://version shows the same details."
    } else {
        "You can also open sid://versions."
    };
    let main = format!(
        r#"<h1>Version</h1><p class="note">{note}</p>{}<p class="note"><a href="sid://settings/help">About Sid</a> · <a href="sid://credits">Open-source notices</a></p>"#,
        facts(snap)
    );
    finish(snap, url.host.as_str(), "Version", main)
}

fn history(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let mut main = if url.path == "clear" {
        String::from(
            r#"<h1>Clear history</h1><p class="note">Remove the pages Sid remembers for this profile.</p>
<form method="post" action="sid://settings/apply/clear-history?back=privacy"><!--sid-form-token-->
<button class="button" name="value" value="confirm">Clear history</button>
<a class="button quiet" href="sid://history">Cancel</a>
</form>"#,
        )
    } else {
        format!(
            r#"<h1>History</h1><p class="note">{} pages in this profile.</p>"#,
            snap.history.len()
        )
    };
    if url.path != "clear" {
        main.push_str(&link_card(
            &snap.history,
            "History is empty.",
            &search_query(url),
        ));
        if !snap.history.is_empty() {
            main.push_str(
                r#"<p><a class="button quiet" href="sid://history/clear">Clear history…</a></p>"#,
            );
        }
    }
    finish(snap, "history", "History", main)
}

fn bookmarks(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let mut main = String::from(r#"<h1>Bookmarks</h1>"#);
    main.push_str(&link_card(
        &snap.bookmarks,
        "No bookmarks yet.",
        &search_query(url),
    ));
    finish(snap, "bookmarks", "Bookmarks", main)
}

fn search_query(url: &InternalUrl) -> String {
    url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "q")
        .map_or_else(String::new, |(_, value)| value.to_lowercase())
}

fn tab_list(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let mut main =
        String::from(r#"<h1>Open tabs</h1><p class="note">Tabs in the current Sid window.</p>"#);
    main.push_str(&link_card(
        &snap.tabs,
        "No tabs are open.",
        &search_query(url),
    ));
    finish(snap, &url.host, "Open tabs", main)
}

fn preferences(snap: &PageSnapshot) -> String {
    let main = format!(
        r#"<h1>Sid preferences</h1><p class="note">The current profile's browser settings.</p>
<div class="card"><table class="kv">
<tr><th>Appearance</th><td>{}</td></tr>
<tr><th>Search engine</th><td>{}</td></tr>
<tr><th>Restore session</th><td>{}</td></tr>
<tr><th>Site exceptions</th><td>{}</td></tr>
</table></div>"#,
        if snap.light { "Light" } else { "Dark" },
        snap.search_engine.name(),
        if snap.restore_session { "On" } else { "Off" },
        snap.site.rules.len()
    );
    finish(snap, "prefs-internals", "Sid preferences", main)
}

fn extensions(
    url: &InternalUrl,
    snap: &PageSnapshot,
    extensions: &[engine_cef::Extension],
) -> String {
    let mut main = String::from(
        r#"<h1>Extensions</h1>
<p class="note">Extensions registered for this Chromium profile. Chrome Web Store installation and extension toolbar controls are unavailable in this build.</p><div class="card">"#,
    );
    if extensions.is_empty() {
        main.push_str(r#"<div class="row">No extensions are listed for this profile.</div>"#);
    }
    for extension in extensions {
        main.push_str(&format!(r#"<div class="row" data-keywords="{}"><div class="text"><strong>{}</strong><span>{}</span></div><span>{}</span></div>"#,
            esc(&extension.name.to_lowercase()), esc(&extension.name), esc(&extension.id), esc(&extension.version)));
    }
    main.push_str("</div>");
    finish(snap, url.host.as_str(), "Extensions", main)
}

fn system(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let (title, note) = match url.host.as_str() {
        "components" => ("Components", "Versions of the bundled browser components."),
        "sandbox" => ("Process sandbox", "Sid uses Chromium’s process sandbox."),
        "profile-internals" => (
            "Profile information",
            "The active profile and its data folder.",
        ),
        _ => ("System", "Details for this Sid process and profile."),
    };
    let main = format!(
        r#"<h1>{title}</h1><p class="note">{note}</p>{}"#,
        facts(snap)
    );
    finish(snap, &url.host, title, main)
}

fn gpu(snap: &PageSnapshot) -> String {
    let main = r#"<h1>Graphics</h1><p class="note">Graphics APIs available to this page in Chromium.</p>
<div class="card"><table class="kv">
<tr><th>WebGL 2</th><td id="webgl2">Waiting</td></tr>
<tr><th>WebGL</th><td id="webgl">Waiting</td></tr>
<tr><th>WebGPU</th><td id="webgpu">Waiting</td></tr>
</table></div>"#;
    let script = r#"
for (const [id, context] of [['webgl2', 'webgl2'], ['webgl', 'webgl']]) {
  let value = 'Unavailable';
  try {
    const gl = document.createElement('canvas').getContext(context);
    if (gl) {
      const info = gl.getExtension('WEBGL_debug_renderer_info');
      value = info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
    }
  } catch {}
  document.querySelector('#' + id).textContent = value;
}
(async () => {
  const entry = document.querySelector('#webgpu');
  try {
    const adapter = await navigator.gpu?.requestAdapter();
    entry.textContent = adapter ? adapter.info.description || 'Available' : 'Unavailable';
  } catch {
    entry.textContent = 'Unavailable';
  }
})();
"#;
    document(snap.light, "Graphics", &pages_nav("gpu"), main, script)
}

fn download_page(
    url: &InternalUrl,
    snap: &PageSnapshot,
    downloads: &[engine_cef::Download],
) -> String {
    use engine_cef::DownloadState;

    let mut main = String::from(
        r#"<h1>Downloads</h1><p class="note">Files Chromium handled in this browser session.</p>"#,
    );
    if downloads.is_empty() {
        main.push_str(r#"<div class="card"><div class="row">No downloads yet.</div></div>"#);
    } else {
        main.push_str(r#"<div class="card">"#);
        for item in downloads {
            let state = match item.state {
                DownloadState::Pending => "Waiting".into(),
                DownloadState::Receiving(percent) if percent >= 0 => {
                    format!("{percent}% downloaded")
                }
                DownloadState::Receiving(_) => "Downloading".into(),
                DownloadState::Complete => "Complete".into(),
                DownloadState::Canceled => "Canceled".into(),
                DownloadState::Interrupted => "Interrupted".into(),
            };
            let name = if item.name.is_empty() {
                "File"
            } else {
                &item.name
            };
            main.push_str(&format!(r#"<div class="row" data-keywords="{}"><div class="text"><strong>{}</strong><span>{}</span></div><span>{state}</span></div>"#,
                esc(&name.to_lowercase()), esc(name), esc(&item.path)));
        }
        main.push_str("</div>");
    }
    main.push_str(r#"<p><a class="button quiet" href="sid://downloads">Refresh</a></p>"#);
    finish(snap, url.host.as_str(), "Downloads", main)
}

fn flags(snap: &PageSnapshot) -> String {
    let main = r#"<h1>Experiments</h1>
<p class="note">Chrome's chrome://flags list changes often and is not part of the Chromium embed Sid uses. These are the switches Sid actually keeps.</p>
<div class="card links">
<a href="sid://settings/appearance">Appearance</a>
<a href="sid://settings/start-page">Start page</a>
<a href="sid://settings/privacy">Privacy</a>
<a href="sid://settings">All settings</a>
</div>"#
        .to_string();
    finish(snap, "flags", "Experiments", main)
}

fn credits(snap: &PageSnapshot) -> String {
    let main = r#"<h1>Credits</h1>
<p class="note">Sid is built from open-source projects. The packaged app keeps Chromium's license notices beside the framework.</p>
<div class="card">
<div class="row"><div class="text"><strong>Chromium</strong><span>The page engine, via Chromium Embedded Framework.</span></div></div>
<div class="row"><div class="text"><strong>CEF</strong><span>The embed Sid uses to host Chromium.</span></div></div>
<div class="row"><div class="text"><strong>GPUI</strong><span>The window, tabs, and toolbar.</span></div></div>
</div>"#
        .to_string();
    finish(snap, "credits", "Credits", main)
}

fn dino(snap: &PageSnapshot) -> String {
    let main = r#"<h1>Dino</h1><p class="note">Press space, or click the picture, to jump.</p><canvas class="game" id="game" width="640" height="180"></canvas><p class="note" id="score">Score 0</p>"#.to_string();
    let html = document(snap.light, "Dino", &pages_nav("dino"), &main, DINO_SCRIPT);
    html
}

fn diagnostic(page: &BuiltinPage, url: &InternalUrl, snap: &PageSnapshot) -> String {
    let path = if url.path.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p class="note">Opened path: <code>/{}</code></p>"#,
            esc(&url.path)
        )
    };
    let main = format!(
        r#"<h1>{}</h1><p class="note">{}</p>{}<p class="note">The live Chrome interface for this address is unavailable in this Sid build.</p><p><a href="sid://about">All pages</a> · <a href="sid://settings">Settings</a></p>"#,
        esc(page.title),
        esc(page.summary),
        path
    );
    finish(snap, page.host, page.title, main)
}

fn removed(page: &BuiltinPage, snap: &PageSnapshot) -> String {
    let main = format!(
        r#"<h1>{}</h1><p class="note">{}</p><p><a href="sid://about">All pages</a></p>"#,
        esc(page.title),
        esc(page.summary)
    );
    finish(snap, page.host, page.title, main)
}

fn command(page: &BuiltinPage, url: &InternalUrl, snap: &PageSnapshot) -> String {
    let path = if url.path.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=\"note\">Sid also ignores the extra path <code>/{}</code>.</p>",
            esc(&url.path)
        )
    };
    let main = format!(
        r#"<h1>{}</h1><p class="warn"><code>chrome://{}</code> is an engine debug command. This address opens a reference page in Sid.</p>{path}"#,
        esc(page.title),
        esc(page.host),
    );
    finish(snap, page.host, page.title, main)
}

fn missing(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let main = format!(
        r#"<h1>Page not available</h1><p class="note"><code>{}</code> is not one of Sid's built-in addresses.</p><p><a href="sid://about">See all pages</a></p>"#,
        esc(&url.address())
    );
    finish(snap, "", "Page not available", main)
}

fn link_card(links: &[(String, String)], empty: &str, query: &str) -> String {
    let links: Vec<_> = links
        .iter()
        .filter_map(|(title, url)| {
            let address = browser_core::navigation_address(url)?;
            (query.is_empty()
                || title.to_lowercase().contains(query)
                || address.to_lowercase().contains(query))
            .then_some((title.as_str(), address))
        })
        .collect();
    if links.is_empty() {
        let empty = if query.is_empty() {
            empty
        } else {
            "No matching pages."
        };
        return format!(
            r#"<div class="card"><div class="row"><div class="text"><span>{empty}</span></div></div></div>"#
        );
    }
    let mut out = String::from(r#"<div class="card">"#);
    for (title, url) in links {
        let label = if title.is_empty() {
            url.as_str()
        } else {
            title
        };
        out.push_str(&format!(
            r#"<a class="link-row" data-keywords="{}" href="{}"><strong>{}</strong><span>{}</span></a>"#,
            esc(&format!("{} {}", label.to_lowercase(), url.to_lowercase())),
            esc(&url),
            esc(label),
            esc(&url)
        ));
    }
    out.push_str("</div>");
    out
}

fn facts(snap: &PageSnapshot) -> String {
    let windowless = if cfg!(target_os = "linux") {
        "On, because this is Linux"
    } else {
        "Off"
    };
    format!(
        r#"<div class="card"><table class="kv">
<tr><th>Sid</th><td>{SID_VERSION}</td></tr>
<tr><th>Chromium</th><td>{CHROMIUM_VERSION}</td></tr>
<tr><th>CEF</th><td>{CEF_VERSION}</td></tr>
<tr><th>System</th><td>{OS} {ARCH}</td></tr>
<tr><th>Profile</th><td>{}</td></tr>
<tr><th>Profile files</th><td><code>{}</code></td></tr>
<tr><th>Windowless rendering</th><td>{windowless}</td></tr>
</table></div>"#,
        esc(&snap.profile_name),
        esc(&snap.profile_path)
    )
}

const DINO_SCRIPT: &str = r#"
const canvas = document.getElementById('game');
const score = document.getElementById('score');
if (canvas) {
  const pen = canvas.getContext('2d');
  let y = 0, velocity = 0, tick = 0, alive = true;
  let obstacles = [520];
  const jump = () => { if (!alive) { restart(); return; } if (y === 0) velocity = 11; };
  const restart = () => { y = 0; velocity = 0; tick = 0; alive = true; obstacles = [520]; requestAnimationFrame(frame); };
  const frame = () => {
    tick += 1;
    if (y > 0 || velocity !== 0) { velocity -= 0.55; y = Math.max(0, y + velocity); if (y === 0) velocity = 0; }
    obstacles = obstacles.map((item) => item - 4).filter((item) => item > -30);
    if (obstacles[obstacles.length - 1] < 340) obstacles.push(680);
    pen.clearRect(0, 0, 640, 180);
    pen.fillStyle = '#8ea2ff';
    pen.fillRect(48, 132 - y, 28, 28);
    pen.fillStyle = '#3a3d4a';
    pen.fillRect(0, 162, 640, 2);
    pen.fillStyle = '#f2f2f4';
    for (const item of obstacles) {
      pen.fillRect(item, 134, 16, 28);
      if (item < 76 && item > 32 && y < 30) alive = false;
    }
    score.textContent = 'Score ' + Math.floor(tick / 8);
    if (alive) requestAnimationFrame(frame);
    else score.textContent += ' · click to try again';
  };
  window.addEventListener('keydown', (event) => {
    if (event.code === 'Space') { event.preventDefault(); jump(); }
  });
  canvas.addEventListener('pointerdown', jump);
  requestAnimationFrame(frame);
}
"#;
