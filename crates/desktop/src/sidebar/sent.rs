//! What the panel's buttons say to the agent, kept apart from how they are drawn (docs/agent-sidebar.md). A run hears
//! the words of an answer as they are, and a suggestion becomes the request once the person sends it: a button that is
//! drawn another way still sends what stands here.

use crate::locale::t;

/// The two answers to a question that asks leave, the one that gives it first: the words the run is told, in the
/// person's language, and whether they give leave. `tool`: the question is about one call of a connected tool.
pub(super) fn permission_answers(tool: bool) -> [(&'static str, bool); 2] {
    let allow = if tool {
        t("Allow this call")
    } else {
        t("Allow for this task")
    };
    [(allow, true), (t("Don’t allow"), false)]
}

/// A way to begin in an empty chat.
pub(super) struct Suggestion {
    pub(super) glyph: &'static str,
    pub(super) words: &'static str,
    /// What a press on it puts in the field, for the person to send or to go on from.
    pub(super) fills: &'static str,
    /// It has Sid act on the page. The others have it read, and answer.
    pub(super) acts: bool,
}

/// The ways to begin in an empty chat, in the person's language. The browsing history is asked with `@history`, as the
/// History page asks it; a private window has none to ask.
pub(super) fn suggestions(private: bool) -> Vec<Suggestion> {
    let itself = |glyph, words| Suggestion {
        glyph,
        words,
        fills: words,
        acts: false,
    };
    let mut ways = vec![
        itself(
            "star",
            t("Find the best-reviewed option on this page and explain why."),
        ),
        Suggestion {
            acts: true,
            ..itself(
                "compose",
                t("Fill in this form with placeholder details and stop before submitting."),
            )
        },
        itself("document", t("Summarize the key facts on this page.")),
    ];
    if !private {
        ways.push(Suggestion {
            glyph: "history",
            words: t("Find a page you visited before: start with @history"),
            fills: "@history ",
            acts: false,
        });
    }
    ways
}
