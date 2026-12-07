use super::{PageSnapshot, controls::*, esc};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let path = std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    card(
        &[
            row(
                "Sid command",
                &path,
                &submit("cli-install", "install", "command-line", "Install command…"),
            ),
            example("Open websites", "sid https://example.com"),
            example("Open Settings", "sid sid://settings"),
            example(
                "Print usage or the installed version",
                "sid --help · sid --version",
            ),
        ]
        .concat(),
    ) + &other_programs(snap)
}

/// Other programs using Sid: the switch, the programs allowed, and how to connect one.
fn other_programs(snap: &PageSnapshot) -> String {
    let control = &snap.control;
    if !control.available || snap.guest {
        return String::new();
    }
    let mut rows = row(
        "Let other programs use Sid",
        "The sid command and AI apps through MCP can then see the tabs of Sid's regular windows and open, read and use their pages, as you could. Sid asks you before each new program; private windows stay out of reach. While this is off, every command is refused (exit code 6), and so is every other program.",
        &switch(
            "control-enabled",
            "command-line",
            "Let other programs use Sid",
            control.enabled,
        ),
    );
    if let Some(failure) = &control.failure {
        rows.push_str(&row("Sid could not listen for programs", failure, ""));
    }
    if !control.connected.is_empty() {
        rows.push_str(&row(
            phrase("Using Sid now: {}", &[&control.connected.join(", ")]),
            "Stop ends their connections; a program allowed until Sid quits is asked again.",
            &submit("control-stop", "stop", "command-line", "Stop"),
        ));
    }
    for (name, path, since) in &control.programs {
        rows.push_str(&row(
            phrase("{} may always use Sid", &[name]),
            phrase("{} · since {}", &[path, since]),
            &submit("control-revoke", path, "command-line", "Remove"),
        ));
    }
    rows.push_str(&row(
        "The MCP entry for an assistant or an editor",
        "Add it to the app's MCP servers; Sid asks you the first time the app uses it.",
        &submit("control-copy-mcp", "copy", "command-line", "Copy"),
    ));
    rows.push_str(&example(
        "Open a page and list its controls",
        "sid open example.com · sid map",
    ));
    rows.push_str(&example(
        "Use a control",
        "sid click 3 · sid fill Email you@example.com --submit",
    ));
    group("Other programs using Sid", "", &rows)
}

fn example(title: &'static str, command: &str) -> String {
    row(title, "", &format!("<code>{}</code>", esc(command)))
}
