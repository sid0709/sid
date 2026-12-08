//! Copying from and pasting into the field the keys of the keymap run, as a person's keys reach it:
//! through a window, to the field that has the keyboard, and from there to the clipboard.

use gpui::{ClipboardItem, KeyBinding, TestAppContext};

use super::*;

/// The keys of a field as `keymap::install` binds them, with the Command key of the Mac.
fn bind_the_keys_of_a_field(app: &mut TestAppContext) {
    app.update(|cx| {
        let field = Some("AddressBar");
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, field),
            KeyBinding::new("cmd-c", Copy, field),
            KeyBinding::new("cmd-x", Cut, field),
            KeyBinding::new("cmd-v", Paste, field),
        ]);
    });
}

/// A field holding `text`, which has the keyboard.
fn field_with<'a>(
    app: &'a mut TestAppContext,
    text: &'static str,
) -> (gpui::Entity<AddressBar>, &'a mut gpui::VisualTestContext) {
    bind_the_keys_of_a_field(app);
    let (field, cx) = app.add_window_view(|_, cx| AddressBar::new(cx, text));
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle.clone();
        window.focus(&focus);
    });
    (field, cx)
}

#[test]
fn what_is_selected_in_the_field_is_copied_by_its_keys() {
    let mut app = TestAppContext::single();
    let (field, cx) = field_with(&mut app, "https://example.org/docs");
    cx.simulate_keystrokes("cmd-a cmd-c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("https://example.org/docs".to_owned())
    );
    // The field keeps what was copied, and a copy changes nothing in it.
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "https://example.org/docs"
    );
}

#[test]
fn the_clipboard_is_pasted_over_the_selection_and_cut_takes_it_out() {
    let mut app = TestAppContext::single();
    let (field, cx) = field_with(&mut app, "old words");
    cx.write_to_clipboard(ClipboardItem::new_string("new words".into()));
    cx.simulate_keystrokes("cmd-a cmd-v");
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "new words"
    );
    cx.simulate_keystrokes("cmd-a cmd-x");
    assert_eq!(field.read_with(cx, |field, _| field.text().to_owned()), "");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("new words".to_owned())
    );
}

#[test]
fn a_line_break_on_the_clipboard_becomes_a_space_in_a_field_of_one_line() {
    let mut app = TestAppContext::single();
    let (field, cx) = field_with(&mut app, "");
    cx.write_to_clipboard(ClipboardItem::new_string("one\ntwo\r\nthree".into()));
    cx.simulate_keystrokes("cmd-v");
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "one two  three"
    );
}

#[test]
fn a_field_of_dots_gives_nothing_to_the_clipboard() {
    let mut app = TestAppContext::single();
    let (field, cx) = field_with(&mut app, "hunter2");
    field.update(cx, |field, _| field.masked = true);
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    cx.simulate_keystrokes("cmd-a cmd-c");
    assert_eq!(clipboard_text_of(cx), Some("before".to_owned()));
    cx.simulate_keystrokes("cmd-x");
    assert_eq!(
        field.read_with(cx, |field, _| field.text().to_owned()),
        "hunter2"
    );
    assert_eq!(clipboard_text_of(cx), Some("before".to_owned()));
}

fn clipboard_text_of(cx: &gpui::VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}
