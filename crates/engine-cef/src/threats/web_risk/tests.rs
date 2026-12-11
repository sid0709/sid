use super::protocol::SearchResults;
use super::workers::{cached, now};
use super::*;

#[test]
fn disabling_or_replacing_a_provider_discards_a_match_already_read_from_it() {
    let shared = Arc::new(Shared::new());
    let (sender, receiver) = mpsc::channel();
    let pending = Pending {
        receiver: Mutex::new(receiver),
        shared: shared.clone(),
    };
    sender
        .send(Some(Match {
            threat: Threat::Malware,
            expires: now() + 60,
        }))
        .unwrap();
    let matched = pending.poll().unwrap().unwrap();
    assert_eq!(matched.threat, Threat::Malware);
    assert!(pending.deliver(|| true));

    shared.stop();
    assert!(!pending.deliver(|| panic!("stopped provider must not publish a warning")));
    assert!(pending.poll().unwrap().is_none());
}

#[test]
fn negative_prefix_cache_does_not_override_an_expired_positive() {
    let entry = SearchResults {
        hits: vec![([1; 32], 100)],
        negative_expires: 200,
        minimum_wait: 0,
    };
    assert_eq!(cached(&entry, &[1; 32], 99), Some(Some(100)));
    assert_eq!(cached(&entry, &[1; 32], 100), None);
    assert_eq!(cached(&entry, &[2; 32], 100), Some(None));
    assert_eq!(cached(&entry, &[2; 32], 200), None);
}

#[test]
fn candidates_require_an_exact_local_prefix_match() {
    let hash = digest(&SHA256, b"example.org/");
    let lists = [
        Arc::new(List {
            prefixes: vec![hash.as_ref()[..6].into()],
            ..List::default()
        }),
        Arc::default(),
    ];
    let found = candidates("https://example.org/test?abc", &lists);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1, hash.as_ref()[..6]);
    assert!(candidates("https://localhost:8080/test?abc", &lists).is_empty());
    assert!(candidates("https://other.example/test?abc", &lists).is_empty());
}
