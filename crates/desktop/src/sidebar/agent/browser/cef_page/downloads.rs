//! The files the run's tabs gave the browser (`Page::downloads`), as the window tells them of Chromium's list and the run's
//! thread reads them.

use engine_cef::DownloadState;
use serde_json::{Value, json};
use sid_harness::browse::{Download, Fetched, PageError};

use super::{super::Event, CefPage, failed};

impl CefPage {
    /// The downloads of the run's tabs. With an address, the file there is downloaded first.
    pub(super) fn listed(&self, address: Option<String>) -> Result<Vec<Download>, PageError> {
        self.call(|reply| Event::Downloads(address, reply)).map(|told| read(&told)).map_err(failed)
    }
}

/// Chromium's downloads as the window answers for them.
pub(in crate::sidebar::agent) fn told(downloads: &[engine_cef::Download]) -> Value {
    let told = downloads.iter().map(|download| {
        // `state` with what goes with it: how much is there, where the file is, or why there is none.
        let (state, with) = match (download.state, download.warning) {
            (DownloadState::Complete, _) => ("kept", json!(download.path)),
            (DownloadState::Canceled, _) => ("not", json!("it was cancelled")),
            (DownloadState::Interrupted, _) => ("not", json!("it stopped before the file was whole")),
            (_, Some(warning)) => ("held", json!(warning.reason())),
            (DownloadState::Receiving(part), None) => ("coming", json!(part)),
            (DownloadState::Pending, None) => ("coming", Value::Null),
        };
        json!({ "id": download.id.to_string(), "name": download.name, "url": download.url, "state": state, "with": with })
    });
    Value::Array(told.collect())
}

fn read(told: &Value) -> Vec<Download> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let read = |item: &Value| {
        let with = &item["with"];
        // A file saved under another name than the site gave (the person's choice, or one there already) is still the site's file.
        let state = match item["state"].as_str()? {
            "kept" => Fetched::Kept(text(with).into()),
            "held" => Fetched::Held(text(with)),
            "not" => Fetched::Not(text(with)),
            // The size is not known yet: CEF answers -1.
            _ => Fetched::Coming(with.as_i64().and_then(|part| u8::try_from(part).ok())),
        };
        Some(Download { id: text(&item["id"]), name: text(&item["name"]), url: text(&item["url"]), state })
    };
    told.as_array().into_iter().flatten().filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_became_of_each_download_reaches_the_run() {
        let entry = |id, state| engine_cef::Download::new(id, "a.pdf", "/downloads/a (1).pdf", "https://files.example/a.pdf", state);
        let mut held = entry(6, DownloadState::Pending);
        held.warning = browser_core::download_warning("setup.pkg", "https://files.example/setup.pkg");
        let list = [
            entry(1, DownloadState::Complete),
            entry(2, DownloadState::Receiving(40)),
            entry(3, DownloadState::Receiving(-1)),
            entry(4, DownloadState::Pending),
            entry(5, DownloadState::Interrupted),
            held,
        ];
        let read = read(&told(&list));
        assert!(read.iter().all(|download| download.name == "a.pdf" && download.url == "https://files.example/a.pdf"));
        assert_eq!(read.iter().map(|download| download.id.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6"]);
        let states: Vec<Fetched> = read.into_iter().map(|download| download.state).collect();
        assert_eq!(states[..4], [Fetched::Kept("/downloads/a (1).pdf".into()), Fetched::Coming(Some(40)), Fetched::Coming(None), Fetched::Coming(None)]);
        assert!(matches!(&states[4], Fetched::Not(why) if why.contains("stopped")), "{:?}", states[4]);
        assert!(matches!(&states[5], Fetched::Held(why) if !why.is_empty()), "{:?}", states[5]);
    }
}
