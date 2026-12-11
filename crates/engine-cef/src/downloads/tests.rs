use super::*;

fn entry(id: u32, state: DownloadState, paused: bool) -> Download {
    Download {
        id,
        name: String::new(),
        path: String::new(),
        url: String::new(),
        state,
        paused,
        warning: None,
        received: 0,
        total: 0,
        speed: 0,
        started_at: None,
        finished_at: None,
    }
}

#[test]
fn only_the_stores_own_fetch_of_an_extension_is_left_to_chromium() {
    assert!(is_store_install(
        "https://clients2.google.com/service/update2/crx?response=redirect&x=id%3Dabc%26uc"
    ));
    assert!(is_store_install(
        "https://update.googleapis.com/service/update2/crx?x=id%3Dabc"
    ));
    for other in [
        "http://clients2.google.com/service/update2/crx",
        "https://clients2.google.com/other",
        "https://evil.example/service/update2/crx",
        "https://example.org/file.crx",
        "",
    ] {
        assert!(!is_store_install(other), "{other}");
    }
}

#[test]
fn a_window_is_told_once_of_the_downloads_its_pages_started() {
    let downloads = Downloads::default();
    downloads.lock().started = vec![3, 4, 3];
    assert!(downloads.take_started(|browser| browser == 3));
    assert!(!downloads.take_started(|browser| browser == 3));
    assert!(downloads.take_started(|browser| browser == 4));
    assert!(downloads.lock().started.is_empty());
}

#[test]
fn progress_adds_up_only_the_downloads_receiving_data() {
    let downloads = Downloads::default();
    assert_eq!(downloads.progress(), DownloadProgress::default());
    {
        let mut state = downloads.lock();
        for item in [
            entry(1, DownloadState::Receiving(40), false),
            entry(2, DownloadState::Receiving(50), true),
            // The size is not known yet: CEF answers -1.
            entry(3, DownloadState::Receiving(-1), false),
            // Waiting, finished or stopped downloads are not under way.
            entry(4, DownloadState::Pending, false),
            entry(5, DownloadState::Complete, false),
            entry(6, DownloadState::Canceled, false),
            entry(7, DownloadState::Interrupted, false),
        ] {
            state.entries.insert(item.id, item);
        }
    }
    assert_eq!(
        downloads.progress(),
        DownloadProgress {
            active: 3,
            paused: 1,
            unknown: 1,
            percent_sum: 90,
        }
    );
}

#[test]
fn a_percentage_over_a_hundred_counts_as_a_hundred() {
    let downloads = Downloads::default();
    downloads
        .lock()
        .entries
        .insert(1, entry(1, DownloadState::Receiving(250), false));
    assert_eq!(downloads.progress().percent_sum, 100);
}
