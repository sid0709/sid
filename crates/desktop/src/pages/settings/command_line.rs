use super::{controls::*, esc};

pub(super) fn page() -> String {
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
    )
}

fn example(title: &str, command: &str) -> String {
    row(title, "", &format!("<code>{}</code>", esc(command)))
}
