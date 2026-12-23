//! A file's name where there may be no room for all of it: it is cut in its middle, so that its end, which says what the
//! file is, always shows.

use gpui::{Div, div, prelude::*};

/// The longest end that is kept whole: a dot with a few letters.
const END: usize = 6;

/// The name before its end, and the end.
fn parted(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 && (2..=END).contains(&name[at..].chars().count()) => name.split_at(at),
        _ => (name, ""),
    }
}

pub(super) fn name(name: &str) -> Div {
    let (before, end) = parted(name);
    div()
        .min_w_0()
        .flex()
        .child(div().min_w_0().truncate().child(before.to_owned()))
        .when(!end.is_empty(), |name| {
            name.child(div().flex_none().child(end.to_owned()))
        })
}

#[cfg(test)]
mod tests {
    use super::parted;

    #[test]
    fn the_end_of_a_name_that_says_its_kind_is_kept_apart() {
        assert_eq!(parted("lamps of 2026.pdf"), ("lamps of 2026", ".pdf"));
        assert_eq!(parted("archive.tar.gz"), ("archive.tar", ".gz"));
        assert_eq!(parted("영수증.xlsx"), ("영수증", ".xlsx"));
        // No end, none of a kind, or one too long to be one.
        for whole in ["notes", ".hidden", "ends with a dot.", "v1.release-notes"] {
            assert_eq!(parted(whole), (whole, ""));
        }
    }
}
