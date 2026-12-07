//! Sharing on Linux, where there is no system share sheet: Sid asks whether to copy the link or to
//! send it by mail (the person's mail client opens a new message through `xdg-open`).
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::io;

use gpui::{App, ClipboardItem, PromptLevel, Window};

use crate::locale::t;

/// The question's buttons, in the order the answers are numbered.
const COPY: usize = 0;
const MAIL: usize = 1;

pub(super) fn show(
    window: &mut Window,
    title: &str,
    address: &str,
    cx: &mut App,
) -> io::Result<()> {
    let (title, address) = (title.trim().to_owned(), address.to_owned());
    let answer = window.prompt(
        PromptLevel::Info,
        t("Share this page"),
        Some(&address),
        &[t("Copy Link"), t("Send by Mail"), t("Cancel")],
        cx,
    );
    window
        .spawn(cx, async move |cx| {
            let Ok(choice) = answer.await else { return };
            let _ = cx.update(|window, cx| match choice {
                COPY => cx.write_to_clipboard(ClipboardItem::new_string(address)),
                MAIL => {
                    let subject = if title.is_empty() { &address } else { &title };
                    if let Err(error) = platform_linux::share::send_by_mail(subject, &address) {
                        drop(window.prompt(
                            PromptLevel::Warning,
                            t("Could not share this page"),
                            Some(&crate::locale::message(error.to_string())),
                            &[t("OK")],
                            cx,
                        ));
                    }
                }
                _ => {}
            });
        })
        .detach();
    Ok(())
}
