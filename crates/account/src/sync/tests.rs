use super::*;

fn wire(size: usize) -> WireRecord {
    WireRecord {
        id: "x".into(),
        updated_at: 1,
        device: String::new(),
        deleted: false,
        schema: 1,
        payload: "a".repeat(size),
        seq: None,
    }
}

#[test]
fn pushes_are_split_below_the_servers_body_limit() {
    let small: Vec<WireRecord> = (0..10).map(|_| wire(100)).collect();
    assert_eq!(chunks(&small).len(), 1);
    let big: Vec<WireRecord> = (0..10).map(|_| wire(300 * 1024)).collect();
    let parts = chunks(&big);
    assert!(parts.len() >= 3);
    assert_eq!(parts.iter().map(|part| part.len()).sum::<usize>(), 10);
    for part in &parts {
        let size: usize = part.iter().map(|wire| wire.payload.len() + 160).sum();
        assert!(size <= PUSH_BUDGET || part.len() == 1);
    }
    assert!(chunks(&[]).is_empty());
    // A record larger than the budget still travels, alone.
    assert_eq!(chunks(&[wire(PUSH_BUDGET + 1)]).len(), 1);
}

#[test]
fn the_default_collections_leave_out_the_reserved_ones() {
    assert!(!DEFAULT_COLLECTIONS.contains(&Collection::Collections));
    assert!(!DEFAULT_COLLECTIONS.contains(&Collection::Annotations));
    assert_eq!(DEFAULT_COLLECTIONS.len(), 8);
}

#[test]
fn reports_say_when_nothing_happened() {
    assert!(CollectionReport::default().is_quiet());
    let mut report = CollectionReport::default();
    report.rejected.push(("id".into(), "bad_timestamp".into()));
    assert!(!report.is_quiet());
    assert!(report.clock_is_ahead());
}
