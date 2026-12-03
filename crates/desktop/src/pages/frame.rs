pub(super) fn document(light: bool, title: &str, nav: &str, main: &str, script: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en" data-theme="{theme}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>{css}</style>
</head>
<body>
<div class="app">
<nav class="nav">{nav}</nav>
<main class="main">{main}</main>
</div>
<script>{script}</script>
</body>
</html>"#,
        theme = if light { "light" } else { "dark" },
        title = esc(title),
        css = CSS,
        nav = nav,
        main = main,
        script = script,
    )
}

pub(super) const FILTER_SCRIPT: &str = r#"
const box = document.querySelector('#find');
document.querySelector('[data-focus]')?.scrollIntoView({block:'start'});
box?.addEventListener('input', () => {
  const query = box.value.trim().toLowerCase();
  for (const card of document.querySelectorAll('[data-keywords]')) {
    card.hidden = query.length > 0 && !card.dataset.keywords.includes(query);
  }
});
"#;

pub(super) fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn brand(title: &str) -> String {
    format!(
        r#"<div class="brand"><span class="mark" aria-hidden="true"></span>{}</div>"#,
        esc(title)
    )
}

pub(super) fn search_box(placeholder: &str) -> String {
    format!(
        r#"<input id="find" class="search" type="search" placeholder="{}" autocomplete="off" aria-label="{}">"#,
        esc(placeholder),
        esc(placeholder)
    )
}

pub(super) fn nav_link(href: &str, label: &str, current: bool) -> String {
    format!(
        r#"<a class="item{current}" href="{href}">{label}</a>"#,
        current = if current { " current" } else { "" },
        href = esc(href),
        label = esc(label),
    )
}

pub(super) fn pages_nav(host: &str) -> String {
    let mut out = brand("Sid");
    out.push_str(&search_box("Search pages"));
    for (href, label, item_host) in [
        ("sid://about", "All pages", "about"),
        ("sid://settings", "Settings", "settings"),
        ("sid://version", "Version", "version"),
        ("sid://history", "History", "history"),
        ("sid://bookmarks", "Bookmarks", "bookmarks"),
        ("sid://downloads", "Downloads", "downloads"),
        ("sid://extensions", "Extensions", "extensions"),
        ("sid://flags", "Experiments", "flags"),
    ] {
        let current = host == item_host || (item_host == "version" && host == "versions");
        out.push_str(&nav_link(href, label, current));
    }
    out
}

const CSS: &str = r##"
:root {
  color-scheme: dark;
  --bg: #121316;
  --nav: #17181d;
  --card: #202128;
  --line: rgba(255,255,255,.08);
  --ink: #f4f4f6;
  --muted: #a1a1ab;
  --accent: #8ea2ff;
  --accent-strong: #4c6fff;
  --wash: rgba(255,255,255,.06);
  --danger: #ffb4ae;
  --shadow: 0 1px 2px rgba(0,0,0,.35);
}
html[data-theme="light"] {
  color-scheme: light;
  --bg: #f3f3f6;
  --nav: #f3f3f6;
  --card: #ffffff;
  --line: #e4e4ea;
  --ink: #1c1c21;
  --muted: #5e5e68;
  --accent: #345eef;
  --accent-strong: #345eef;
  --wash: #ececf1;
  --danger: #b4332d;
  --shadow: 0 1px 2px rgba(20,20,30,.06);
}
* { box-sizing: border-box; }
html, body { margin: 0; min-height: 100%; background: var(--bg); color: var(--ink); }
body {
  font: 13px/1.45 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  letter-spacing: -0.011em;
}
a { color: var(--accent); }
.app { display: grid; grid-template-columns: 248px minmax(0, 1fr); min-height: 100vh; }
.nav {
  position: sticky; top: 0; height: 100vh; overflow: auto;
  padding: 28px 14px 32px; background: var(--nav);
}
.brand {
  display: flex; align-items: center; gap: 10px;
  padding: 0 10px 16px; font-size: 18px; font-weight: 600; letter-spacing: -0.03em;
}
.mark {
  width: 22px; height: 22px; border-radius: 7px; flex: none;
  background: linear-gradient(145deg, #b7c6ff, #3d6cf5);
  box-shadow: inset 0 0 0 1px rgba(255,255,255,.28);
}
.search {
  width: 100%; margin: 0 0 12px; padding: 8px 10px; border-radius: 10px;
  border: 1px solid var(--line); background: var(--card); color: var(--ink);
  font: inherit; outline: none;
}
.search:focus { border-color: var(--accent); }
.nav a.item {
  display: block; margin: 1px 0; padding: 7px 10px; border-radius: 8px;
  color: var(--ink); text-decoration: none; font-weight: 600;
}
.nav a.item:hover { background: var(--wash); }
.nav a.item.current { background: var(--wash); color: var(--accent); }
.nav .group {
  margin: 16px 10px 6px; color: var(--muted); font-size: 11px; font-weight: 600;
  letter-spacing: .04em; text-transform: uppercase;
}
.main { max-width: 780px; padding: 32px 40px 80px; }
h1 { margin: 0 0 8px; font-size: 28px; line-height: 1.15; letter-spacing: -0.04em; font-weight: 600; }
h2 { margin: 26px 0 8px; font-size: 16px; letter-spacing: -0.02em; }
.note { margin: 0 0 14px; color: var(--muted); max-width: 62ch; }
.card {
  background: var(--card); border: 1px solid var(--line); border-radius: 16px;
  box-shadow: var(--shadow); overflow: hidden; margin: 0 0 8px;
}
.row {
  display: flex; align-items: center; justify-content: space-between; gap: 18px;
  padding: 13px 16px; min-height: 52px;
}
.row + .row, a.link-row + a.link-row, .links a + a { box-shadow: inset 0 1px 0 var(--line); }
.row .text { min-width: 0; }
.row strong, a.link-row strong { display: block; font-weight: 600; letter-spacing: -0.011em; }
.row span, a.link-row span, .sub { color: var(--muted); font-size: 12px; }
.switch {
  width: 36px; height: 20px; border-radius: 999px; background: #5a5a64; position: relative;
  flex: none; text-decoration: none;
}
.switch::after {
  content: ""; position: absolute; top: 2px; left: 2px; width: 16px; height: 16px;
  border-radius: 50%; background: white; transition: transform .15s ease;
}
.switch.on { background: var(--accent-strong); }
.switch.on::after { transform: translateX(16px); }
.text-button, .links a {
  color: var(--accent); font-weight: 600; text-decoration: none; white-space: nowrap;
}
.links a { display: block; padding: 12px 16px; }
.links a:hover, a.link-row:hover, .text-button:hover { text-decoration: underline; }
a.link-row {
  display: flex; flex-direction: column; gap: 2px; padding: 12px 16px;
  color: inherit; text-decoration: none;
}
a.link-row strong { color: var(--accent); }
.swatches { display: flex; gap: 10px; align-items: center; }
a.swatch {
  width: 22px; height: 22px; border-radius: 50%; display: inline-block; text-decoration: none;
  box-shadow: inset 0 0 0 1px rgba(0,0,0,.18);
}
a.swatch.current { outline: 2px solid var(--accent); outline-offset: 2px; }
.button, button.button {
  display: inline-flex; align-items: center; height: 30px; padding: 0 12px; border-radius: 999px;
  border: 0; cursor: pointer; font: inherit;
  background: var(--accent-strong); color: white; font-weight: 600; text-decoration: none;
}
.button:hover { text-decoration: none; filter: brightness(1.08); }
.button.quiet { background: var(--wash); color: var(--ink); }
table.kv { width: 100%; border-collapse: collapse; }
table.kv th, table.kv td { text-align: left; padding: 10px 16px; vertical-align: top; }
table.kv th { width: 168px; color: var(--muted); font-weight: 600; }
table.kv tr + tr th, table.kv tr + tr td { box-shadow: inset 0 1px 0 var(--line); }
code, .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; word-break: break-all; }
.warn { color: var(--danger); }
.banner {
  margin: 0 0 16px; padding: 12px 14px; border-radius: 12px; background: var(--wash); color: var(--muted);
}
canvas.game { width: 100%; height: 180px; background: #101218; border-radius: 16px; display: block; }
section { scroll-margin-top: 24px; }
@media (max-width: 760px) {
  .app { grid-template-columns: 1fr; }
  .nav { position: relative; height: auto; }
  .main { padding: 24px 16px 64px; }
}
"##;
