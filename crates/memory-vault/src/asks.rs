//! What the chat keeps in the vault as the person answers a run: a detail a form needs, a yes or
//! no a run stopped on, and the answers a run offers to keep. The words are those the person and
//! the run are told.

use sid_harness::learn::Proposal;
use unicode_segmentation::UnicodeSegmentation;

use crate::{Entry, Store};

/// What a question's card says when the person asked to keep the answer private and it could not
/// be: the card stays open.
pub const NOT_PRIVATE: &str =
    "It could not be kept privately. Untick Keep private, or fill it in on the page yourself.";

/// The longest title a question gives a kept answer.
const LONGEST_TITLE: usize = 110;

/// What a run is told of an answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Text(String),
    /// Kept as a private detail: the run is told its key, its name and, apart from the model,
    /// its words.
    Private {
        key: String,
        label: String,
        value: String,
    },
}

/// What became of an answer to a question for a detail.
#[derive(Debug, PartialEq, Eq)]
pub struct Answered {
    /// What the question's card says from now on.
    pub card: String,
    /// What the person is shown to have said.
    pub said: String,
    /// What a run that goes on is told.
    pub reply: Reply,
    /// The message that goes on with the task when the run has ended.
    pub follow_up: String,
}

/// An answer to a yes-or-no question a run stopped on.
#[derive(Debug, PartialEq, Eq)]
pub struct Fact {
    /// The line the result's card gains.
    pub saved: String,
    /// The message that goes on with the task.
    pub message: String,
}

impl Store {
    /// Keeps the answer to a question for a detail of the person's (`about` what the vault calls
    /// it, else the question) under `Answers/`: a private note when the person keeps it private.
    /// Nothing for an empty answer; `NOT_PRIVATE` when it could not be kept privately.
    pub fn answer_detail(
        &mut self,
        about: &str,
        question: &str,
        text: &str,
        private: bool,
    ) -> Result<Option<Answered>, &'static str> {
        let value = text.trim();
        if value.is_empty() {
            return Ok(None);
        }
        let title = detail_title(about, question);
        let kept = self.keep_detail(&title, value, private);
        answered(&title, value, question, private, kept).map(Some)
    }

    /// Keeps the Yes or No the person pressed under the question, as one of their answers.
    pub fn answer_fact(&mut self, question: &str, yes: bool) -> Fact {
        let answer = yes_or_no(yes);
        let title = fact_title(question);
        self.add_answer(&title, answer);
        Fact {
            saved: format!("Saved to your answers: {title} — {answer}"),
            message: fact_message(question, yes),
        }
    }
}

/// As `Store::answer_detail`, in a window with no vault to keep the answer in.
pub fn answer_unkept(
    about: &str,
    question: &str,
    text: &str,
    private: bool,
) -> Result<Option<Answered>, &'static str> {
    let value = text.trim();
    if value.is_empty() {
        return Ok(None);
    }
    answered(
        &detail_title(about, question),
        value,
        question,
        private,
        None,
    )
    .map(Some)
}

/// What goes on with the task once the person pressed Yes or No under a question.
pub fn fact_message(question: &str, yes: bool) -> String {
    format!("{}. That is my answer to: {question}", yes_or_no(yes))
}

fn yes_or_no(yes: bool) -> &'static str {
    if yes { "Yes" } else { "No" }
}

fn detail_title(about: &str, question: &str) -> String {
    fact_title(if about.is_empty() { question } else { about })
}

/// What became of an answer, `kept` as the note it was written to, if any.
fn answered(
    title: &str,
    value: &str,
    question: &str,
    private: bool,
    kept: Option<Entry>,
) -> Result<Answered, &'static str> {
    if private && kept.is_none() {
        return Err(NOT_PRIVATE);
    }
    let card = match (&kept, private) {
        (None, _) => "Sent to the run. It could not be kept in your vault.".to_owned(),
        (Some(_), true) => format!("Kept privately in your vault as {title}."),
        (Some(_), false) => format!("Kept in your vault as {title}."),
    };
    let said = if private {
        format!("{title}: given privately")
    } else {
        value.to_owned()
    };
    let follow_up = if private {
        format!(
            "I gave my {title} privately; it is kept in my vault. That is my answer to: {question}"
        )
    } else {
        format!("{value}. That is my answer to: {question}")
    };
    let reply = match kept {
        Some(note) if private => Reply::Private {
            key: note.id,
            label: note.path,
            value: value.to_owned(),
        },
        _ => Reply::Text(value.to_owned()),
    };
    Ok(Answered {
        card,
        said,
        reply,
        follow_up,
    })
}

/// A question as the title of a kept answer: one line, no slash (which would make a folder), and
/// short enough to read in the list of answers.
pub fn fact_title(question: &str) -> String {
    let line = question
        .replace('/', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if line.graphemes(true).count() <= LONGEST_TITLE {
        return line;
    }
    let cut: String = line.graphemes(true).take(LONGEST_TITLE).collect();
    let cut = cut.rfind(' ').map_or(cut.as_str(), |end| &cut[..end]);
    format!("{cut}…")
}

/// Whether a question is put to be answered with yes or no: it starts with an auxiliary verb and
/// ends with a question mark.
pub fn is_yes_no(question: &str) -> bool {
    let text = question.trim();
    if !text.ends_with('?') {
        return false;
    }
    text.split(' ')
        .find(|word| !word.is_empty())
        .is_some_and(|first| {
            matches!(
                first.to_lowercase().as_str(),
                "do" | "does"
                    | "did"
                    | "are"
                    | "is"
                    | "am"
                    | "was"
                    | "were"
                    | "have"
                    | "has"
                    | "had"
                    | "will"
                    | "would"
                    | "can"
                    | "could"
                    | "should"
                    | "shall"
                    | "may"
                    | "might"
            )
        })
}

/// The answers of a run's proposals that can be kept, each with its title and its words trimmed.
pub fn keepable(proposals: Vec<Proposal>) -> Vec<Proposal> {
    proposals
        .into_iter()
        .filter(|proposal| matches!(proposal.kind.as_str(), "" | "answer"))
        .filter_map(|mut proposal| {
            proposal.text = proposal.text.trim().to_owned();
            proposal.title = proposal.title.trim().to_owned();
            (!proposal.text.is_empty()).then_some(proposal)
        })
        .collect()
}

/// What the person is told of the answers a run offers to keep.
pub fn offer(count: usize) -> String {
    let count = if count == 1 {
        "1 answer".to_owned()
    } else {
        format!("{count} answers")
    };
    format!("I can keep {count} from this run for next time. Nothing is saved unless you say so.")
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeMap,
        rc::Rc,
    };

    use crate::SecretStore;

    use super::*;

    /// A keychain in memory, which may be told to refuse.
    #[derive(Clone, Default)]
    struct Keys {
        values: Rc<RefCell<BTreeMap<String, String>>>,
        refuse: Rc<Cell<bool>>,
    }

    impl SecretStore for Keys {
        fn has(&self, key: &str) -> bool {
            self.values.borrow().contains_key(key)
        }
        fn get(&self, key: &str) -> Option<String> {
            self.values.borrow().get(key).cloned()
        }
        fn set(&self, key: &str, value: &str) -> bool {
            if self.refuse.get() {
                return false;
            }
            self.values.borrow_mut().insert(key.into(), value.into());
            true
        }
        fn delete(&self, key: &str) {
            self.values.borrow_mut().remove(key);
        }
    }

    fn store() -> (tempfile::TempDir, Store, Keys) {
        let folder = tempfile::tempdir().unwrap();
        let keys = Keys::default();
        let store = Store::open(folder.path(), Box::new(keys.clone()));
        (folder, store, keys)
    }

    #[test]
    fn a_title_is_one_line_without_a_slash_and_cut_at_a_space() {
        assert_eq!(fact_title(" Visa /  work\npermit? "), "Visa - work permit?");
        let long = format!("{} end", "word ".repeat(30));
        let title = fact_title(&long);
        assert!(title.ends_with("word…"), "{title}");
        assert!(title.chars().count() <= 111);
        assert_eq!(
            fact_title(&"x".repeat(120)),
            format!("{}…", "x".repeat(110))
        );
    }

    #[test]
    fn a_yes_or_no_question_starts_with_an_auxiliary() {
        assert!(is_yes_no("Do you need a visa?"));
        assert!(is_yes_no("  Are you over 18? "));
        assert!(!is_yes_no("What is your visa?"));
        assert!(!is_yes_no("Do you need a visa"));
        assert!(!is_yes_no("?"));
    }

    #[test]
    fn an_answer_is_kept_and_told_to_the_run() {
        let (_folder, mut vault, keys) = store();
        let answered = vault
            .answer_detail(
                "Mobile phone number",
                "What is your number?",
                " 555 0100 ",
                false,
            )
            .unwrap()
            .unwrap();
        assert_eq!(answered.card, "Kept in your vault as Mobile phone number.");
        assert_eq!(answered.said, "555 0100");
        assert_eq!(answered.reply, Reply::Text("555 0100".into()));
        assert_eq!(
            answered.follow_up,
            "555 0100. That is my answer to: What is your number?"
        );
        let kept = vault
            .entries()
            .iter()
            .find(|e| e.path == "Answers/Mobile phone number");
        assert_eq!(kept.map(|e| e.text.as_str()), Some("555 0100"));

        let answered = vault
            .answer_detail("", "Your ID number?", "123-45-6789", true)
            .unwrap()
            .unwrap();
        assert_eq!(
            answered.card,
            "Kept privately in your vault as Your ID number?."
        );
        assert_eq!(answered.said, "Your ID number?: given privately");
        let Reply::Private { key, label, value } = answered.reply else {
            panic!("a private answer is told by its key");
        };
        assert_eq!(label, "Answers/Your ID number?");
        assert_eq!(value, "123-45-6789");
        assert_eq!(keys.get(&key).as_deref(), Some("123-45-6789"));
        assert_eq!(vault.answer_detail("a", "b", "  ", true), Ok(None));
        keys.refuse.set(true);
        assert_eq!(
            vault.answer_detail("Other", "q", "v", true),
            Err(NOT_PRIVATE)
        );
    }

    #[test]
    fn a_yes_is_saved_as_an_answer() {
        let (_folder, mut vault, _) = store();
        let fact = vault.answer_fact("Do you need a visa?", true);
        assert_eq!(
            fact.saved,
            "Saved to your answers: Do you need a visa? — Yes"
        );
        assert_eq!(
            fact.message,
            "Yes. That is my answer to: Do you need a visa?"
        );
        assert!(
            vault
                .entries()
                .iter()
                .any(|e| e.path == "Answers/Do you need a visa?" && e.text == "Yes")
        );
    }

    #[test]
    fn only_answers_with_words_are_offered() {
        let proposal = |kind: &str, text: &str| Proposal {
            id: "p1".into(),
            kind: kind.into(),
            title: " Why us ".into(),
            text: text.into(),
        };
        let kept = keepable(vec![
            proposal("answer", " Because. "),
            proposal("note", "x"),
            proposal("answer", "  "),
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].title.as_str(), kept[0].text.as_str()),
            ("Why us", "Because.")
        );
        assert_eq!(
            offer(1),
            "I can keep 1 answer from this run for next time. Nothing is saved unless you say so."
        );
        assert!(offer(3).starts_with("I can keep 3 answers"));
    }
}
