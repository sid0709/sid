use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs,
    rc::Rc,
    time::Duration,
};

use sid_harness::ports::{Error, ModelRequest, ModelResponse, Usage};

use super::{
    entries::{NO_PATH, NOT_KEPT},
    persistence::SAVE_AFTER,
    *,
};
use crate::analyze::{Reader, Reading};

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

/// Reads the text of a `.pdf`, and nothing of anything else.
struct Words;

impl Reader for Words {
    fn read(&self, file: &Path, name: &str, _folder: &Path, _reads_images: bool) -> Reading {
        match fs::read_to_string(file) {
            Ok(text) if name.ends_with(".pdf") => Reading::Text(text),
            _ => Reading::Nothing("it is not a kind that can be read".into()),
        }
    }
}

struct Memos;

impl Model for Memos {
    fn complete(&self, request: ModelRequest) -> Result<ModelResponse, Error> {
        let path = request.messages[1]
            .text
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches("Path: ")
            .to_owned();
        Ok(ModelResponse {
            content: format!("A memo of {path}"),
            usage: Usage {
                cost: 0.001,
                ..Usage::default()
            },
            ..ModelResponse::default()
        })
    }
    fn name(&self) -> &str {
        "memos"
    }
}

struct Models(Option<&'static str>);

impl Analysis for Models {
    fn model(&self) -> AnalysisModel {
        AnalysisModel {
            id: "test/model".into(),
            reads_images: true,
            input_dollars_per_million: Some(1.0),
            price_text: "$1.00 / 1M".into(),
        }
    }
    fn client(&self, _: &AnalysisModel) -> Result<Box<dyn Model + Send + Sync>, String> {
        match self.0 {
            Some(why) => Err(why.into()),
            None => Ok(Box::new(Memos)),
        }
    }
}

fn open(directory: &Path, keys: &Keys) -> Store {
    Store::open(directory, Box::new(keys.clone()))
        .with_analysis(Arc::new(Words), Box::new(Models(None)))
}

fn settle(store: &mut Store) {
    let started = Instant::now();
    while store.is_busy() {
        store.pump();
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            store.activity()
        );
        thread::sleep(Duration::from_millis(2));
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn paths(store: &Store) -> Vec<&str> {
    store
        .entries()
        .iter()
        .map(|entry| entry.path.as_str())
        .collect()
}

#[test]
fn notes_are_kept_and_a_private_note_keeps_its_words_in_the_keychain() {
    let home = tempfile::tempdir().unwrap();
    let keys = Keys::default();
    let mut store = open(home.path(), &keys);
    assert!(store.add_note("Personal details", "First name: Jane", false));
    assert!(store.add_note("Private/National ID", "123-45-6789", true));
    assert!(!store.add_note("Private/Empty", "   ", true));
    assert!(!store.add_note(" / ", "x", false));
    assert_eq!(store.notice(), NO_PATH);
    let file = fs::read_to_string(store.path()).unwrap();
    assert!(
        file.contains("First name: Jane") && !file.contains("123-45-6789"),
        "{file}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            fs::metadata(store.path()).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    drop(store);
    let mut store = open(home.path(), &keys);
    assert!(store.has_secret("national_id"));
    assert_eq!(store.allowed_secrets()["national_id"], "123-45-6789");
    assert!(store.update_note("national_id", "Private/ID", Some("")));
    assert_eq!(keys.get("national_id").as_deref(), Some("123-45-6789"));
    assert!(store.update_note("national_id", "Private/ID", Some("999")));
    assert_eq!(keys.get("national_id").as_deref(), Some("999"));
    keys.refuse.set(true);
    assert!(!store.add_note("Private/Other", "x", true));
    assert_eq!(store.notice(), NOT_KEPT);
    store.remove("national_id");
    assert!(!keys.has("national_id") && store.entries().len() == 1);
}

#[test]
fn a_detail_answered_again_is_kept_once() {
    let home = tempfile::tempdir().unwrap();
    let keys = Keys::default();
    let mut store = open(home.path(), &keys);
    let first = store.keep_detail("Salary", "100", false).unwrap();
    let again = store.keep_detail(" Salary ", " 120 ", false).unwrap();
    assert_eq!((first.id, again.text.as_str()), (again.id.clone(), "120"));
    let secret = store.keep_detail("PIN", "4321", true).unwrap();
    assert_eq!(
        (secret.path.as_str(), keys.get(&secret.id).as_deref()),
        ("Answers/PIN", Some("4321"))
    );
    store.keep_detail("PIN", "8765", true).unwrap();
    assert_eq!(keys.get(&secret.id).as_deref(), Some("8765"));
    let why = store.add_answer("Why", "Because").unwrap();
    assert_eq!(store.add_answer("Why", " Because "), Some(why));
    store.add_answer("Why", "Another").unwrap();
    assert_eq!(
        paths(&store),
        [
            "Answers/Salary",
            "Answers/PIN",
            "Answers/Why",
            "Answers/Why 2"
        ]
    );
}

#[test]
fn files_are_imported_and_described() {
    let home = tempfile::tempdir().unwrap();
    let source = home.path().join("Src");
    write(&source.join("a.pdf"), "about a");
    write(&source.join("b.pdf"), "about b");
    write(&source.join("sub/notes.txt"), "words");
    write(&source.join("pic.png"), "png");
    let keys = Keys::default();
    let mut store = open(&home.path().join("vault"), &keys);
    store.import(&[source]);
    assert_eq!(store.activity(), Activity::Looking);
    settle(&mut store);
    assert_eq!(
        store.report(),
        ["Imported 3 new files, 1 text file as notes."]
    );
    assert_eq!(store.undescribed_count(), 3);
    store.describe_all();
    settle(&mut store);
    assert_eq!(
        store.report(),
        [
            "Described 2 files in 2 calls, 0 s, $0.0020.",
            "Src/pic.png \u{2014} it is not a kind that can be read"
        ]
    );
    let memo = store.book().entry_at("Src/a.pdf").unwrap();
    assert_eq!(
        (memo.memo.as_str(), memo.analyzed),
        ("A memo of Src/a.pdf", true)
    );
    store.describe_all();
    settle(&mut store);
    assert_eq!(store.undescribed_count(), 1);
    let id = store.book().entry_at("Src/b.pdf").unwrap().id.clone();
    store.toggle_lock(&id);
    store.describe_again(&id);
    assert_eq!(
        store.report(),
        ["The files are locked, so they are left alone. Unlock one to describe it."]
    );
}

#[test]
fn a_big_import_waits_for_a_yes() {
    let home = tempfile::tempdir().unwrap();
    let source = home.path().join("Src");
    write(&source.join("a.pdf"), "a");
    write(&source.join("b.pdf"), "b");
    let keys = Keys::default();
    let mut store = open(&home.path().join("vault"), &keys).with_confirm_above(2);
    store.import(std::slice::from_ref(&source));
    settle(&mut store);
    let pending = store.pending().unwrap();
    assert_eq!((pending.files, pending.notes, pending.bytes), (2, 0, 2));
    store.import(std::slice::from_ref(&source));
    assert_eq!(store.notice(), WAIT);
    store.confirm_pending_import();
    settle(&mut store);
    assert_eq!(store.entries().len(), 2);
}

#[test]
fn many_files_wait_for_a_yes_before_they_are_described() {
    let home = tempfile::tempdir().unwrap();
    let source = home.path().join("Src");
    for i in 0..25 {
        write(&source.join(format!("f{i:02}.pdf")), &format!("file {i}"));
    }
    let keys = Keys::default();
    let mut store = open(&home.path().join("vault"), &keys);
    store.import(&[source]);
    settle(&mut store);
    store.describe_all();
    settle(&mut store);
    let question = store.pending_describe().unwrap().question.clone();
    assert!(
        question.starts_with("That is 25 calls to test/model, about 8 thousand tokens"),
        "{question}"
    );
    store.cancel_pending_describe();
    assert_eq!(store.report(), ["Not sent. Nothing was described."]);
    store.describe_all();
    settle(&mut store);
    store.confirm_pending_describe();
    settle(&mut store);
    assert_eq!(store.undescribed_count(), 0);
}

#[test]
fn a_missing_key_is_said() {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join("a.pdf"), "a");
    let keys = Keys::default();
    let mut store = Store::open(home.path().join("vault"), Box::new(keys)).with_analysis(
        Arc::new(Words),
        Box::new(Models(Some("There is no key for the model."))),
    );
    store.import(&[home.path().join("a.pdf")]);
    settle(&mut store);
    store.describe_all();
    settle(&mut store);
    assert_eq!(store.notice(), "There is no key for the model.");
}

#[test]
fn another_profiles_vault_is_brought_in() {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join("cv.pdf"), "cv");
    let (theirs, mine) = (Keys::default(), Keys::default());
    let mut source = open(&home.path().join("a"), &theirs);
    source.add_note("About", "I like Rust", false);
    source.add_note("Private/PIN", "4321", true);
    source.add_note("Same", "same", false);
    source.add_note("Clash", "theirs", false);
    source.import(&[home.path().join("cv.pdf")]);
    settle(&mut source);
    let mut store = open(&home.path().join("b"), &mine);
    store.add_note("Same", "same", false);
    store.add_note("Clash", "mine", false);
    store.import_vault(&mut source, "Work");
    assert_eq!(
        store.report(),
        [
            "Brought in 2 notes (1 private) and 1 file from Work.",
            "1 was here already.",
            "1 kept as it is here, since this vault has something else under that name: Clash",
        ]
    );
    assert_eq!(mine.get("pin").as_deref(), Some("4321"));
    assert!(store.disk().exists("cv.pdf"));
    store.import_vault(&mut source, "Work");
    assert_eq!(store.report()[0], "Nothing new came from Work.");
}

#[test]
fn a_file_that_cannot_be_read_is_set_aside_and_a_newer_one_is_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let keys = Keys::default();
    write(&home.path().join("a/vault.json"), "not json");
    let store = open(&home.path().join("a"), &keys);
    assert!(
        store
            .notice()
            .starts_with("vault.json is not JSON. It was kept as vault.json.unreadable-")
    );
    assert!(!store.path().exists());
    let newer = r#"{"version":3,"entries":[]}"#;
    write(&home.path().join("b/vault.json"), newer);
    let mut store = open(&home.path().join("b"), &keys);
    store.add_note("A", "b", false);
    assert_eq!(
        store.notice(),
        "What you change in the vault is not saved: vault.json is from a newer version of Sid."
    );
    assert_eq!(fs::read_to_string(store.path()).unwrap(), newer);
}

#[test]
fn a_vault_of_version_1_is_moved_once() {
    let home = tempfile::tempdir().unwrap();
    write(
        &home.path().join("vault.json"),
        r#"{"version":1,"profile":[{"key":"city","label":"City","value":"Berlin","policy":"fill"}]}"#,
    );
    let keys = Keys::default();
    let store = open(home.path(), &keys);
    assert_eq!(
        store.notice(),
        "Your earlier vault was moved into the Memory Vault: 1 notes and 0 files. The old file is kept as vault.v1.json.bak, and the old résumés are still in the resumes folder."
    );
    assert!(home.path().join("vault.v1.json.bak").exists());
    assert!(
        fs::read_to_string(store.path())
            .unwrap()
            .contains("\"version\" : 2")
    );
}

#[test]
fn typing_a_memo_is_written_a_moment_later() {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join("a.pdf"), "a");
    let keys = Keys::default();
    let mut store = open(&home.path().join("vault"), &keys);
    store.import(&[home.path().join("a.pdf")]);
    settle(&mut store);
    let id = store.entries()[0].id.clone();
    store.set_memo(&id, "Typed ");
    assert!(store.needs_pump() && !fs::read_to_string(store.path()).unwrap().contains("Typed"));
    thread::sleep(SAVE_AFTER);
    store.pump();
    assert!(
        !store.needs_pump()
            && fs::read_to_string(store.path())
                .unwrap()
                .contains("\"memo\" : \"Typed\"")
    );
}
