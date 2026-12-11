//! The entries of the menu for the media and the image under it.

use super::*;

/// Google Lens's search for a web image, by its address: the image's address goes to Google
/// only when the person chooses this.
pub(super) fn lens_search(image: &str) -> Option<String> {
    let image = web_address(image)?;
    let mut lens = url::Url::parse("https://lens.google.com/uploadbyurl").ok()?;
    lens.query_pairs_mut().append_pair("url", &image);
    Some(lens.into())
}

/// Play, mute, loop, controls and picture-in-picture for the video or audio under the menu,
/// and its address.
pub(super) fn media_entries(
    media: &browser_core::PageMedia,
    id: TabId,
    x: i32,
    y: i32,
) -> Vec<Entry> {
    let act = |label: &'static str, action: &'static str| {
        Entry::item(label, move |view, window, cx| {
            view.close_popup(window, cx);
            view.control_media(id, x, y, action, window, cx);
        })
    };
    let noun = if media.video { "Video" } else { "Audio" };
    let mut entries = vec![
        if media.paused {
            act("Play", "play")
        } else {
            act("Pause", "pause")
        },
        act(if media.muted { "Unmute" } else { "Mute" }, "mute").enabled(media.has_audio),
        act("Loop", "loop")
            .checked(media.looping)
            .enabled(media.can_loop),
        act("Show Controls", "controls")
            .checked(media.controls)
            .enabled(media.can_toggle_controls),
    ];
    if media.video {
        entries.push(
            act("Picture in Picture", "pip")
                .checked(media.in_picture_in_picture)
                .enabled(media.can_picture_in_picture),
        );
    }
    if let Some(source) = &media.source {
        let (open, save) = (source.clone(), source.clone());
        entries.extend([
            Separator,
            Entry::item(
                format!("Open {noun} in New Tab"),
                move |view, window, cx| {
                    view.open_bookmark_tabs(vec![open.clone()], None, window, cx);
                },
            ),
            Entry::item(format!("Save {noun} As..."), move |view, window, cx| {
                view.save_page_context(id, save.clone(), window, cx)
            }),
            copy(
                if media.video {
                    "Copy Video Address"
                } else {
                    "Copy Audio Address"
                },
                source.clone(),
            ),
        ]);
    }
    entries.push(Separator);
    entries
}
