//! The Web Store's install button in Sid's name from the first paint: the Store's own HTML says
//! "Add to Chrome" for every browser, and the page's script (`store_words.js`) could only change it
//! once the page was drawn, so the Store's words showed while it was late or the Store drew the
//! button again. The HTML of a Store page is changed as it arrives instead: only a label that is the
//! whole text of an element (`>Add to Chrome<`), never the words of a description, and the script
//! still covers what the Store draws later from its own scripts.

use std::sync::Mutex;

use cef::*;

/// The labels, as they are between `>` and `<` in the Store's HTML, and Sid's.
const LABELS: [(&str, &str); 4] = [
    (">Add to Chrome<", ">Add to Sid<"),
    (">Remove from Chrome<", ">Remove from Sid<"),
    (">Chrome에 추가<", ">Sid에 추가<"),
    (">Chrome에서 삭제<", ">Sid에서 삭제<"),
];

/// The longest label: a label that starts this close to the end of what has arrived may go on in
/// what comes next, so those bytes wait.
fn longest() -> usize {
    LABELS
        .iter()
        .map(|(label, _)| label.len())
        .max()
        .unwrap_or(0)
}

/// The Store's HTML as it arrives, with the labels swapped, a piece at a time.
#[derive(Default)]
pub(crate) struct LabelStream {
    /// What arrived and was not given back yet: it may hold the start of a label.
    waiting: Vec<u8>,
}

impl LabelStream {
    /// Takes the next piece of the page and gives back what is certain.
    pub(crate) fn push(&mut self, piece: &[u8]) -> Vec<u8> {
        self.waiting.extend_from_slice(piece);
        let safe = self.waiting.len().saturating_sub(longest() - 1);
        self.swap_until(safe)
    }

    /// The page has all arrived: the rest.
    pub(crate) fn finish(&mut self) -> Vec<u8> {
        let all = self.waiting.len();
        self.swap_until(all)
    }

    /// Gives back what starts before `end`, with every label in it swapped. A label that starts
    /// before `end` is whole by then (`end` keeps the longest label's length, less one, back).
    fn swap_until(&mut self, end: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(end);
        let mut at = 0;
        while at < end {
            if self.waiting[at] == b'>'
                && let Some((label, sid)) = LABELS
                    .iter()
                    .find(|(label, _)| self.waiting[at..].starts_with(label.as_bytes()))
            {
                out.extend_from_slice(sid.as_bytes());
                at += label.len();
                continue;
            }
            out.push(self.waiting[at]);
            at += 1;
        }
        self.waiting.drain(..at);
        out
    }
}

/// What the filter has to give Chromium.
#[derive(Default)]
struct Pending {
    stream: LabelStream,
    out: Vec<u8>,
    sent: usize,
}

wrap_response_filter! {
    struct StoreLabels { pending: std::sync::Arc<Mutex<Pending>> }
    impl ResponseFilter {
        fn init_filter(&self) -> i32 { 1 }

        // Chromium calls with each piece of the page, and with none when it asks for what is
        // still to give (the output was full, or the page has all arrived).
        fn filter(
            &self,
            data_in: Option<&mut Vec<u8>>,
            data_in_read: Option<&mut usize>,
            data_out: Option<&mut Vec<u8>>,
            data_out_written: Option<&mut usize>,
        ) -> ResponseFilterStatus {
            let mut pending = self.pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let pending = &mut *pending;
            match data_in {
                Some(piece) => {
                    let swapped = pending.stream.push(piece);
                    pending.out.extend_from_slice(&swapped);
                    if let Some(read) = data_in_read {
                        *read = piece.len();
                    }
                }
                // Nothing left from before: the page has all arrived (or a full output buffer was
                // followed by nothing, where the rest only loses a label cut in two).
                None if pending.sent == pending.out.len() => {
                    let rest = pending.stream.finish();
                    pending.out.extend_from_slice(&rest);
                }
                None => {}
            }
            let mut written = 0;
            if let Some(buffer) = data_out {
                written = buffer.len().min(pending.out.len() - pending.sent);
                buffer[..written].copy_from_slice(&pending.out[pending.sent..pending.sent + written]);
                pending.sent += written;
            }
            if let Some(count) = data_out_written {
                *count = written;
            }
            if pending.sent == pending.out.len() {
                pending.out.clear();
                pending.sent = 0;
            }
            if pending.out.is_empty() && pending.stream.waiting.is_empty() {
                ResponseFilterStatus::DONE
            } else {
                ResponseFilterStatus::NEED_MORE_DATA
            }
        }
    }
}

/// The filter of one Store page's HTML.
pub(crate) fn filter() -> ResponseFilter {
    StoreLabels::new(std::sync::Arc::default())
}

#[cfg(test)]
mod tests {
    use super::LabelStream;

    fn through(pieces: &[&str]) -> String {
        let mut stream = LabelStream::default();
        let mut out = Vec::new();
        for piece in pieces {
            out.extend(stream.push(piece.as_bytes()));
        }
        out.extend(stream.finish());
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_buttons_label_says_sid_however_the_page_arrives() {
        let page =
            r#"<button><span class="a">Add to Chrome</span></button><p>Remove from Chrome</p>"#;
        let want = r#"<button><span class="a">Add to Sid</span></button><p>Remove from Sid</p>"#;
        assert_eq!(through(&[page]), want);
        // Cut at every place: a label in two pieces is still found.
        for cut in 1..page.len() {
            assert_eq!(through(&[&page[..cut], &page[cut..]]), want, "cut at {cut}");
        }
        // A byte at a time.
        let bytes: Vec<String> = page.chars().map(String::from).collect();
        let pieces: Vec<&str> = bytes.iter().map(String::as_str).collect();
        assert_eq!(through(&pieces), want);
    }

    #[test]
    fn only_a_whole_label_changes() {
        for text in [
            "<p>Add to Chrome to start</p>",
            "<p>Chrome Web Store</p>",
            "<p>Click Add to Chrome</p>",
            "<a href=\"x\">Add to Chrome now</a>",
        ] {
            assert_eq!(through(&[text]), text, "{text}");
        }
    }

    #[test]
    fn the_korean_store_says_sid_too() {
        assert_eq!(
            through(&["<span>Chrome에 추가</span>", "<span>Chrome에서 삭제</span>"]),
            "<span>Sid에 추가</span><span>Sid에서 삭제</span>"
        );
        // Cut inside a Korean letter: the bytes wait, nothing is broken.
        let page = "<span>Chrome에 추가</span>";
        for cut in 1..page.len() {
            let (a, b) = page.as_bytes().split_at(cut);
            let mut stream = LabelStream::default();
            let mut out = stream.push(a);
            out.extend(stream.push(b));
            out.extend(stream.finish());
            assert_eq!(String::from_utf8(out).unwrap(), "<span>Sid에 추가</span>");
        }
    }
}
