//! The toolbar's list of downloads, as Chrome's download bubble: the downloads of the last day,
//! the newest first, each with how far it got (a bar, the bytes, the time left) and what can be
//! done with it (pause, go on, cancel, open it, show it in its folder, keep or discard a held one,
//! try again), and the way to the full history. It opens by itself when a page of the window starts
//! a download (`window/engine.rs`), as Chrome's bubble does.

use design_tokens::radius;
use std::time::{SystemTime, UNIX_EPOCH};

use engine_cef::{Download, DownloadState};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::accent,
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    window::{BrowserWindow, downloads::DownloadCommand},
};

use super::rows::{actionable, menu_row};

/// How many downloads the list shows.
const SHOWN: usize = 8;

/// The list, under the toolbar's download button.
pub(in crate::chrome::popup) fn downloads(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let items = browser.engine.recent_downloads(SHOWN);
    let now = now();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(10.))
        .pt(px(12.))
        .pb(px(8.))
        .child(heading(palette, cx))
        .when(items.is_empty(), |panel| {
            panel.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .text_size(px(12.5))
                    .text_color(rgb(palette.muted))
                    .child(t("No downloads in the last day.")),
            )
        })
        .children(
            items
                .iter()
                .map(|item| row(browser, item, now, palette, cx)),
        )
        .child(footer(palette, cx))
}

fn heading(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(10.))
        .pb(px(4.))
        .child(
            div()
                .flex_1()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("Recent download history")),
        )
        .child(
            actionable(
                div()
                    .id("downloads-close")
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(radius::button(28.))
                    .child(icon("close", 13., palette.muted)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.close_popup(window, cx)
            })),
        )
}

/// One download: its picture, its name, how it is doing, and its buttons. A finished one opens
/// when it is pressed.
fn row(
    browser: &BrowserWindow,
    item: &Download,
    now: u64,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = item.id;
    let held = item.warning.is_some();
    let under_way = !held
        && matches!(
            item.state,
            DownloadState::Pending | DownloadState::Receiving(_)
        );
    let finished = item.state == DownloadState::Complete && !held;
    let ended = matches!(
        item.state,
        DownloadState::Canceled | DownloadState::Interrupted
    );
    let name = shown_name(item);
    let percent = match item.state {
        DownloadState::Receiving(percent) if percent >= 0 => Some(percent.min(100) as f32),
        _ => None,
    };
    let line = div()
        .id(("download-row", id as usize))
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(12.))
        .child(
            div()
                .size(px(34.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .bg(rgb(palette.wash))
                .child(icon(
                    if held { "warning" } else { "doc-blank" },
                    18.,
                    if held { 0xd93025 } else { palette.muted },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(ended, |name| name.opacity(0.6))
                        .line_clamp(2)
                        .child(SharedString::from(name)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(rgb(if held { 0xd93025 } else { palette.muted }))
                        .truncate()
                        .child(SharedString::from(status(item, now))),
                )
                .when(under_way, |text| {
                    text.child(bar(percent, item.paused, palette))
                }),
        )
        .children(buttons(browser, item, palette, cx));
    if finished {
        actionable(line, palette).on_click(super::listen(cx, move |view, _, _, cx| {
            view.run_download_command(DownloadCommand::Open, id, cx)
        }))
    } else {
        line
    }
}

/// The name a download is shown by, as Chrome's bubble shows it: the file's own name where it is
/// saved (a second "file.pdf" is "file (1).pdf"; the Web Store's is "<id>_<n>.crx"), else the name
/// the site gave it.
fn shown_name(item: &Download) -> String {
    std::path::Path::new(&item.path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && !name.ends_with(".crdownload"))
        .map(str::to_owned)
        .or_else(|| (!item.name.is_empty()).then(|| item.name.clone()))
        .unwrap_or_else(|| t("File").to_owned())
}

/// How far a download under way is: a thin bar, accent coloured, grey while paused.
fn bar(percent: Option<f32>, paused: bool, palette: Palette) -> Div {
    let fill = percent.unwrap_or(0.) / 100.;
    div()
        .mt(px(3.))
        .h(px(4.))
        .w_full()
        .rounded(px(2.))
        .bg(rgb(palette.line))
        .child(
            div()
                .h_full()
                .w(gpui::relative(fill.clamp(0., 1.)))
                .rounded(px(2.))
                .bg(rgb(if paused {
                    palette.muted
                } else {
                    accent(palette)
                })),
        )
}

/// The buttons at a download's end.
fn buttons(
    browser: &BrowserWindow,
    item: &Download,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<Stateful<Div>> {
    let id = item.id;
    let overlay = browser.viewport.overlay_cell();
    let mut buttons = Vec::new();
    let mut add = |key: &'static str, glyph: &'static str, label: &'static str, command| {
        buttons.push(
            actionable(
                div()
                    .id((key, id as usize))
                    .size(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(radius::button(30.))
                    .child(icon(glyph, 15., palette.ink))
                    .tooltip(crate::hint::hint(
                        t(label),
                        overlay.clone(),
                        crate::controls::Tones::of(palette).dark,
                    )),
                palette,
            )
            .on_click(super::listen(cx, move |view, _, _, cx| {
                view.run_download_command(command, id, cx);
                cx.notify();
            })),
        );
    };
    if item.warning.is_some() {
        add("download-keep", "check", "Keep", DownloadCommand::Keep);
        add(
            "download-discard",
            "trash",
            "Discard",
            DownloadCommand::Discard,
        );
        return buttons;
    }
    match item.state {
        DownloadState::Pending | DownloadState::Receiving(_) => {
            if item.paused {
                add("download-resume", "play", "Resume", DownloadCommand::Resume);
            } else {
                add("download-pause", "pause", "Pause", DownloadCommand::Pause);
            }
            add(
                "download-cancel",
                "close",
                "Cancel",
                DownloadCommand::Cancel,
            );
        }
        DownloadState::Complete => {
            add(
                "download-reveal",
                "folder",
                "Show in folder",
                DownloadCommand::Reveal,
            );
        }
        DownloadState::Interrupted | DownloadState::Canceled => {
            add(
                "download-retry",
                "reload",
                "Try again",
                DownloadCommand::Retry,
            );
        }
    }
    buttons
}

/// The full history, on the downloads page.
fn footer(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .flex_col()
        .mt(px(4.))
        .pt(px(6.))
        .border_t_1()
        .border_color(rgb(palette.line))
        .child(
            actionable(
                menu_row(
                    "downloads-history",
                    "history",
                    t("Full download history"),
                    palette,
                )
                .child(icon("external", 14., palette.muted)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.close_popup(window, cx);
                view.open_builtin("sid://settings/downloads/history", window, cx);
            })),
        )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// What the line under a download's name says, as Chrome's bubble says it: "↓ 18.1/31.2 MB • 2
/// seconds left", "31.2 MB • Done", "483 B • 9 hours ago".
fn status(item: &Download, now: u64) -> String {
    if let Some(warning) = item.warning {
        return t(warning.reason()).to_owned();
    }
    match item.state {
        DownloadState::Pending => t("Starting…").to_owned(),
        DownloadState::Receiving(_) if item.paused => {
            format!("{} • {}", t("Paused"), progress(item.received, item.total))
        }
        DownloadState::Receiving(_) => {
            let got = format!("↓ {}", progress(item.received, item.total));
            match time_left(item.received, item.total, item.speed) {
                Some(left) => format!("{got} • {left}"),
                None => got,
            }
        }
        DownloadState::Complete => {
            let ended = item.finished_at().map(|at| now.saturating_sub(at));
            let when = match ended {
                Some(seconds) if seconds >= 60 => ago(seconds),
                _ => t("Done").to_owned(),
            };
            match size(item.total.max(item.received)) {
                Some(size) => format!("{size} • {when}"),
                None => when,
            }
        }
        DownloadState::Canceled => t("Canceled").to_owned(),
        DownloadState::Interrupted => t("Failed").to_owned(),
    }
}

/// The unit a number of bytes is told in, and its size.
fn unit(bytes: i64) -> (&'static str, f64) {
    const KB: f64 = 1024.;
    let value = bytes as f64;
    if value < KB {
        ("B", 1.)
    } else if value < KB * KB {
        ("KB", KB)
    } else if value < KB * KB * KB {
        ("MB", KB * KB)
    } else {
        ("GB", KB * KB * KB)
    }
}

/// `bytes` in `unit`: one decimal under a hundred, none above, none for bytes.
fn amount(bytes: i64, (unit, scale): (&'static str, f64)) -> String {
    if unit == "B" {
        return bytes.to_string();
    }
    let value = bytes as f64 / scale;
    if value < 100. {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    }
}

/// A size as "483 B", "78.7 KB", "31.2 MB". None when it is not known.
fn size(bytes: i64) -> Option<String> {
    (bytes > 0).then(|| {
        let unit = unit(bytes);
        format!("{} {}", amount(bytes, unit), unit.0)
    })
}

/// What came of what there is: "18.1/31.2 MB" in the total's unit, or what came when the total is
/// not known.
fn progress(received: i64, total: i64) -> String {
    if total > 0 {
        let unit = unit(total);
        format!(
            "{}/{} {}",
            amount(received.max(0), unit),
            amount(total, unit),
            unit.0
        )
    } else {
        size(received).unwrap_or_else(|| "0 B".to_owned())
    }
}

/// The time left at the speed now: "2 seconds left", "5 minutes left", "1 hour left".
fn time_left(received: i64, total: i64, speed: i64) -> Option<String> {
    if total <= 0 || speed <= 0 || received >= total {
        return None;
    }
    let seconds = ((total - received) as f64 / speed as f64).ceil() as u64;
    Some(match seconds {
        0..=1 => t("1 second left").to_owned(),
        2..=59 => phrase("{} seconds left", &[&seconds]),
        60..=119 => t("1 minute left").to_owned(),
        120..=3599 => phrase("{} minutes left", &[&seconds.div_ceil(60)]),
        3600..=7199 => t("1 hour left").to_owned(),
        _ => phrase("{} hours left", &[&(seconds / 3600)]),
    })
}

/// How long ago a download ended: "Just now", "1 minute ago", "9 hours ago", "2 days ago".
fn ago(seconds: u64) -> String {
    match seconds {
        0..=59 => t("Just now").to_owned(),
        60..=119 => t("1 minute ago").to_owned(),
        120..=3599 => phrase("{} minutes ago", &[&(seconds / 60)]),
        3600..=7199 => t("1 hour ago").to_owned(),
        7200..=86_399 => phrase("{} hours ago", &[&(seconds / 3600)]),
        86_400..=172_799 => t("1 day ago").to_owned(),
        _ => phrase("{} days ago", &[&(seconds / 86_400)]),
    }
}

#[cfg(test)]
mod tests {
    use super::{ago, progress, size, time_left};

    #[test]
    fn sizes_are_told_as_chrome_tells_them() {
        assert_eq!(size(483).as_deref(), Some("483 B"));
        assert_eq!(size(80_589).as_deref(), Some("78.7 KB"));
        assert_eq!(size(32_715_571).as_deref(), Some("31.2 MB"));
        assert_eq!(size(150 * 1024 * 1024).as_deref(), Some("150 MB"));
        assert_eq!(size(0), None);
        assert_eq!(size(-1), None);
    }

    #[test]
    fn what_came_is_told_in_the_unit_of_the_whole() {
        assert_eq!(progress(18_979_225, 32_715_571), "18.1/31.2 MB");
        assert_eq!(progress(512, 32_715_571), "0.0/31.2 MB");
        assert_eq!(progress(2_048, -1), "2.0 KB");
        assert_eq!(progress(0, 0), "0 B");
    }

    #[test]
    fn the_time_left_follows_the_speed() {
        assert_eq!(
            time_left(18_979_225, 32_715_571, 7_000_000).as_deref(),
            Some("2 seconds left")
        );
        assert_eq!(time_left(0, 100, 100).as_deref(), Some("1 second left"));
        assert_eq!(
            time_left(0, 600 * 1024, 1024).as_deref(),
            Some("10 minutes left")
        );
        assert_eq!(
            time_left(0, 3 * 3600 * 10, 10).as_deref(),
            Some("3 hours left")
        );
        assert_eq!(time_left(10, 100, 0), None, "no speed yet");
        assert_eq!(time_left(10, -1, 100), None, "no size known");
        assert_eq!(time_left(100, 100, 100), None, "all there");
    }

    #[test]
    fn an_ended_download_says_how_long_ago() {
        assert_eq!(ago(5), "Just now");
        assert_eq!(ago(90), "1 minute ago");
        assert_eq!(ago(9 * 60), "9 minutes ago");
        assert_eq!(ago(9 * 3600 + 5), "9 hours ago");
        assert_eq!(ago(86_400), "1 day ago");
        assert_eq!(ago(3 * 86_400), "3 days ago");
    }
}
