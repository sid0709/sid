//! What a DevTools request answered, and the answers that came before their caller waited for them. Chromium answers some methods in
//! its own process at once (`Page.getNavigationHistory`, `Page.navigateToHistoryEntry`), and CEF hands such an answer to the observer
//! while `execute_dev_tools_method` is still running, before the caller has the ID to wait under. Dropped, every such request waited
//! out its caller's deadline: 10 seconds a look in the agent's runs of 2026-12-09 and 12-10. Kept here, the caller takes it as soon
//! as the call returns.

use std::cell::RefCell;
use std::collections::VecDeque;

use serde_json::Value;

use super::{PageReply, traffic::Traffic};

/// How many early answers are kept. One nobody takes (an answer to another DevTools client of the page) is the first to go.
const KEPT: usize = 16;

/// The answers that came before their request was waited for, the newest last: each one's ID, whether it succeeded, and its text.
#[derive(Default)]
pub(super) struct Early(VecDeque<(i32, i32, Option<Vec<u8>>)>);

impl Early {
    pub(super) fn keep(&mut self, id: i32, success: i32, result: Option<&[u8]>) {
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back((id, success, result.map(<[u8]>::to_vec)));
    }

    /// The answer to the request `id`, when it came early.
    pub(super) fn take(&mut self, id: i32) -> Option<(i32, Option<Vec<u8>>)> {
        let at = self.0.iter().position(|(kept, ..)| *kept == id)?;
        self.0
            .remove(at)
            .map(|(_, success, result)| (success, result))
    }
}

/// A request's answer as its caller reads it.
pub(super) fn reply(success: i32, result: Option<&[u8]>) -> PageReply {
    result
        .filter(|bytes| !bytes.is_empty())
        .map_or(Ok(Value::Null), serde_json::from_slice)
        .map_err(|error| error.to_string())
        .and_then(|value| {
            if success == 0 {
                Err(value["message"]
                    .as_str()
                    .unwrap_or("Chromium rejected the page request.")
                    .to_owned())
            } else if value.get("exceptionDetails").is_some() {
                Err("The page changed or could not complete the requested operation.".into())
            } else {
                Ok(value)
            }
        })
}

/// Keeps the body a request of the page's own scripts answered (`Network.getResponseBody`).
pub(super) fn keep_body(
    traffic: &RefCell<Traffic>,
    request: &str,
    success: i32,
    result: Option<&[u8]>,
) {
    let value = result.and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
    if let (true, Some(value)) = (success != 0, value) {
        traffic.borrow_mut().body(request, &value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_early_answer_is_taken_once_and_the_oldest_nobody_took_goes_first() {
        let mut early = Early::default();
        early.keep(7, 1, Some(br#"{"currentIndex":1,"entries":[]}"#));
        let (success, result) = early.take(7).expect("the answer to 7 came early");
        assert_eq!(
            reply(success, result.as_deref()).unwrap()["currentIndex"],
            1
        );
        assert!(early.take(7).is_none(), "an answer is taken once");
        for id in 100..100 + KEPT as i32 + 1 {
            early.keep(id, 1, None);
        }
        assert!(
            early.take(100).is_none(),
            "the oldest one went to make room"
        );
        assert!(early.take(101).is_some());
    }

    #[test]
    fn a_reply_is_the_value_the_error_chromium_gave_or_the_page_failing() {
        assert_eq!(reply(1, None).unwrap(), Value::Null);
        assert_eq!(
            reply(0, Some(br#"{"code":-32000,"message":"No history"}"#)).unwrap_err(),
            "No history"
        );
        let thrown = br#"{"result":{},"exceptionDetails":{"text":"Uncaught"}}"#;
        assert!(
            reply(1, Some(thrown))
                .unwrap_err()
                .starts_with("The page changed")
        );
    }
}
