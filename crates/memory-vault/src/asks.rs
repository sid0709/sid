//! What the chat keeps in the vault as the person answers a run: a detail a form needs, a yes or
//! no a run stopped on, and the answers a run offers to keep. The words are those the person and
//! the run are told.

// Whether a question is a yes-or-no one, and which answers a run offers may be kept, are the harness's now
// (docs/agent-core.md H2.4.4): its question loop asks them.
pub use sid_harness::{learn::keepable, run::is_yes_no};
// The words of an answer, kept or not, are the harness's (docs/agent-core.md H4.2): a phone with no
// vault answers as a window with none.
pub use sid_harness::answers::{
    Answered, NOT_PRIVATE, Reply, answer_unkept, fact_message, fact_title,
};
use sid_harness::answers::{KeptNote, answered, detail_title, yes_or_no};

use crate::Store;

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
        let kept = self
            .keep_detail(&title, value, private)
            .map(|note| KeptNote {
                id: note.id,
                path: note.path,
            });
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
    use sid_harness::learn::Proposal;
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
