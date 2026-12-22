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
        browser: 0,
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

#[test]
fn a_page_is_given_its_own_downloads_only() {
    let downloads = Downloads::default();
    for (id, browser) in [(1, 5), (2, 6), (3, 5), (4, 0)] {
        let mut item = entry(id, DownloadState::Complete, false);
        item.browser = browser;
        downloads.lock().entries.insert(id, item);
    }
    let of = |browser: i32| downloads.of(|id| id == browser).iter().map(|item| item.id).collect::<Vec<_>>();
    assert_eq!((of(5), of(6), of(7)), (vec![1, 3], vec![2], vec![]));
    assert!(downloads.of(|_| true).iter().all(|item| item.id != 4), "one whose page is not known is nobody's");
}

#[test]
fn a_download_is_asked_where_to_go_by_the_preference_unless_it_was_said_otherwise() {
    let address = "https://files.example/report.pdf";
    for prefers in [false, true] {
        let downloads = Downloads::default();
        downloads.set_preferences(&DownloadPreferences { prompt: prefers, ..Default::default() });
        let asks = || downloads.lock().asks(address);
        assert_eq!(asks(), prefers);
        downloads.prompt_for(address, !prefers);
        assert_eq!(asks(), !prefers);
        assert_eq!(asks(), prefers, "said for one download");
        downloads.prompt_for(address, !prefers);
        downloads.clear_prompt(address);
        assert_eq!(asks(), prefers);
    }
}
