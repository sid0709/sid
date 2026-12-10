//! Highlights and notes on the page that is open. The profile keeps them (`browser_core::Annotations`)
//! by the text they cover; the page script (`annotate.js`) reads the page's text, this window
//! finds each highlight in it (in Rust, off the main thread) and sends the places back to be
//! painted. The page cannot send anything to Sid, so the window asks: it asks again a few times
//! after a page loads, because pages change after they load, and gives up quietly. A private
//! window keeps none and paints none.

mod edit;
mod highlight;
mod script;
#[cfg(test)]
mod tests;

use std::time::Duration;

use browser_core::{
    Annotation, AnnotationFound, HighlightColor, TabId, annotation_key, locate_annotations,
};
use engine_cef::{AnnotateRequest, PageRequest};
use gpui::{AsyncWindowContext, Context, Timer, WeakEntity, Window};
use serde_json::{Value, json};

use super::{BrowserWindow, page_interaction::PageInteraction};

pub(crate) use self::edit::AnnotationEdit;
use self::script::*;

/// What the window remembers of highlights between one poll and the next.
#[derive(Default)]
pub(crate) struct AnnotationState {
    /// The tab and address the highlights were last painted for, so that each page is looked at
    /// once.
    handled: Option<(TabId, String)>,
    /// A highlight to scroll to once its page shows: where a click in the list leads.
    jump: Option<u64>,
}

/// How long the page is given to answer the script, and how long a note may be written.
const ANSWER: Duration = Duration::from_secs(8);

const NOTE_TIME: Duration = Duration::from_secs(600);

/// When the page is looked at again after its first painting: pages go on changing.
const LOOK_AGAIN: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(6)];

fn data(reply: &Value) -> Option<&Value> {
    reply
        .pointer("/result/value")
        .filter(|value| !value.is_null())
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
