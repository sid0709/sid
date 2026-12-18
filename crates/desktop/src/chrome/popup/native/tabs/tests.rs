use super::*;

/// Which of the entries can be chosen.
fn enabled(entries: &[Entry]) -> Vec<bool> {
    entries
        .iter()
        .map(|entry| matches!(entry, Entry::Item(item) if item.enabled))
        .collect()
}

fn a_tab() -> TabId {
    browser_core::Tabs::default().open(NEW_TAB.into())
}

#[test]
fn a_tab_that_is_alone_starts_a_split_view_with_one_entry_and_a_pinned_one_cannot() {
    assert_eq!(enabled(&split_entries(a_tab(), false, false)), [true]);
    assert_eq!(enabled(&split_entries(a_tab(), false, true)), [false]);
}

#[test]
fn a_tab_in_a_split_view_offers_to_separate_it_and_to_swap_its_sides() {
    assert_eq!(enabled(&split_entries(a_tab(), true, false)), [true, true]);
}
