use super::*;

#[test]
fn consent_defaults_to_ask_and_disabling_revokes_approval() {
    let folder = tempfile::tempdir().unwrap();
    let mut store = CrashStore::begin(folder.path());
    let path = folder.path().join("chromium/Crash Reports/pending");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("first.dmp"), [0; 64]).unwrap();
    store
        .settings
        .add(dumps::discover(&store.buckets).remove(0));
    assert_eq!(store.settings.consent, Consent::Ask);
    assert!(!store.settings.queue[0].approved);
    store.settings.endpoint = Some("https://crash.example.com/submit".into());
    store.apply(Action::Send).unwrap();
    assert!(store.settings.queue[0].approved);
    store.apply(Action::Consent(Consent::Never)).unwrap();
    assert!(!path.join("first.dmp").exists());
    assert!(store.settings.queue.is_empty());
    assert!(store.apply(Action::Send).is_err());
}

#[test]
fn a_private_or_unknown_launch_cannot_contribute_dumps() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("chromium/Crash Reports/pending");
    fs::create_dir_all(&path).unwrap();
    let marker = folder.path().join("crash-regular-launch");
    fs::write(path.join("old.dmp"), [0; 64]).unwrap();
    let first = CrashStore::begin(folder.path());
    assert!(first.settings.queue.is_empty());
    fs::write(marker, b"private").unwrap();
    fs::write(path.join("private.dmp"), [0; 64]).unwrap();
    let second = CrashStore::begin(folder.path());
    assert!(second.settings.queue.is_empty());
}

#[test]
fn a_known_regular_launch_queues_dumps_with_approval_bound_to_the_endpoint() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("crash-regular-launch"), b"1").unwrap();
    let path = folder.path().join("chromium/Crash Reports/pending");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("eligible.dmp"), [0; 64]).unwrap();
    let mut store = CrashStore::begin(folder.path());
    assert_eq!(store.settings.queue.len(), 1);
    assert!(!store.settings.queue[0].approved);
    store.settings.endpoint = Some("https://example.test/submit".into());
    store.apply(Action::Consent(Consent::Always)).unwrap();
    assert!(store.settings.queue[0].approved);
    store.settings.endpoint = Some("https://different.test/submit".into());
    store.settings.check_endpoint_consent();
    assert_eq!(store.settings.consent, Consent::Ask);
    assert!(!store.settings.queue[0].approved);
}

#[test]
fn retries_have_exponential_backoff_with_a_cap() {
    assert_eq!(retry_delay(1), Duration::from_secs(30));
    assert_eq!(retry_delay(3), Duration::from_secs(120));
    assert!(retry_delay(u32::MAX) <= Duration::from_secs(86_400));
}
