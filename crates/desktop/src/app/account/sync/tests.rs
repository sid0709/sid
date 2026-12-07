use super::*;
use crate::app::account::tests::sample_account;

#[test]
fn window_ranges_round_trip_and_older_flat_snapshots_still_open() {
    let account = sample_account();
    let state = account.session_state().unwrap();
    let tab = |path: &str| RemoteTab {
        title: path.into(),
        url: format!("https://example.org/{path}"),
        pinned: false,
        last_used: None,
        group: None,
    };
    let windows = vec![
        TabWindow {
            name: "Work".into(),
            tabs: vec![tab("work"), tab("more")],
        },
        TabWindow {
            name: "Reference".into(),
            tabs: vec![tab("reference")],
        },
    ];
    let wire = tabs_record(&state, &windows, 1).unwrap();
    let record = TabsRecord::from_record(&wire).unwrap();
    let taken = tab_windows(record);
    assert_eq!(taken[0].name, "Work");
    assert_eq!(taken[0].tabs, windows[0].tabs);
    assert_eq!(taken[1].name, "Reference");
    assert_eq!(taken[1].tabs, windows[1].tabs);

    let older = TabsRecord::of("Phone", "android", vec![tab("from-phone")], 0);
    let taken = tab_windows(older);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].tabs, [tab("from-phone")]);
}
