use std::fs;

use super::*;
use serde_json::json;
use sid_harness::observe::Focus;
use sid_harness::observe::{ActionResult, Observation};
use sid_harness::page::{PageMap, PageNode};

fn put(base: &Path, path: &str, bytes: &[u8]) {
    let file = base.join(FILES_FOLDER).join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, bytes).unwrap();
}

fn file(id: &str, path: &str, sha: &str, memo: &str) -> VaultFile {
    VaultFile {
        id: id.into(),
        path: path.into(),
        disk: PathBuf::from(format!("/vault/{path}")),
        sha256: sha.into(),
        memo: memo.into(),
        star: false,
        lock: false,
    }
}

#[test]
fn a_bad_entry_is_left_out_and_never_the_whole_vault() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "Resume/Go/Jane Doe.pdf", b"%PDF go");
    let entries = [
        json!({"id": "n1", "kind": "note", "path": "Personal details", "text": "First name: Jane"}),
        json!({"kind": "note", "path": "No id", "text": "x"}),
        json!({"id": "n2", "kind": "note", "path": "../outside", "text": "x"}),
        json!({"id": "n3", "kind": "note", "path": "/absolute", "text": "x"}),
        json!({"id": "n4", "kind": "note", "path": "A//B", "text": "x"}),
        json!({"id": "n5", "kind": "note", "path": "personal DETAILS", "text": "cased otherwise"}),
        json!({"id": "n1", "kind": "note", "path": "Another", "text": "the same id"}),
        json!({"id": "n6", "kind": "video", "path": "Clip"}),
        json!({"id": "f1", "kind": "file", "path": "Resume/Go/Jane Doe.pdf", "sha256": "AA", "memo": "Go résumé"}),
        json!({"id": "f2", "kind": "file", "path": "Resume/Missing.pdf"}),
        json!({"id": "Bad Id", "kind": "note", "path": "Spaced", "text": "x"}),
        json!("not even an object"),
    ];
    let memory = load(&entries, dir.path());
    let labels: Vec<&str> = memory
        .vault
        .fields
        .iter()
        .map(|f| f.label.as_str())
        .collect();
    assert_eq!(labels, ["Personal details"]);
    assert_eq!(memory.documents.len(), 1);
    assert_eq!(memory.documents[0].file.id, "f1");
    assert_eq!(memory.documents[0].file.sha256, "aa");
}

/// The file 2.75.1 writes (`app/Tests/vault/golden/vault.json`) is read as the app means it.
#[test]
fn the_file_the_app_writes_is_read_as_the_app_means_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("vault.json"),
        include_str!("../../tests/golden/vault.json"),
    )
    .unwrap();
    for path in [
        "Resume - Jane/Go + Rust/Jane Doe.pdf",
        "Resume - Jane/Go + Rust/Jane Doe.docx",
        "Resume - Jane/C# + Angular/Jane Doe.pdf",
    ] {
        put(dir.path(), path, b"%PDF");
    }
    let run = read(dir.path());
    let details = run
        .vault
        .fields
        .iter()
        .find(|f| f.label == "Personal details")
        .unwrap();
    assert_eq!(
        (details.value.as_str(), details.policy, details.sensitive),
        ("First name: Jane\nCity: Berlin", Policy::Fill, false)
    );
    let private = run
        .vault
        .fields
        .iter()
        .find(|f| f.key == "national_id")
        .unwrap();
    assert_eq!(
        (
            private.label.as_str(),
            private.policy,
            private.sensitive,
            private.value.as_str()
        ),
        ("Private/National ID", Policy::Ask, true, "")
    );
    assert_eq!(run.vault.fields.len(), 3);
    assert!(run.vault.answers.is_empty());
    assert_eq!(
        run.resources.len(),
        2,
        "a pdf and a docx of one name are one document"
    );
    let go = &run.resources[0];
    assert_eq!(
        (go.id.as_str(), go.description.as_str()),
        ("f000001", "Resume - Jane/Go + Rust/Jane Doe.pdf")
    );
    assert_eq!(
        (go.memo.as_str(), go.default, go.ask),
        ("Backend résumé: Go and Rust, 8 years.", true, false)
    );
    assert_eq!(
        (go.name.as_str(), go.media_type.as_str()),
        ("Jane Doe.pdf", "application/pdf")
    );
    let angular = &run.resources[1];
    assert_eq!(
        (
            angular.id.as_str(),
            angular.memo.as_str(),
            angular.default,
            angular.ask
        ),
        ("f000003", "", false, true)
    );
    let copy = run.file_for("").unwrap().to_owned();
    assert_eq!(
        copy,
        dir.path()
            .join(FILES_FOLDER)
            .join("Resume - Jane/Go + Rust/Jane Doe.pdf")
    );
    assert_eq!(
        run.label_of(&copy),
        Some("Resume - Jane/Go + Rust/Jane Doe.pdf")
    );
    assert!(
        run.file_for("f000002").is_none(),
        "the docx is not a document of its own"
    );
}

#[test]
fn a_private_note_has_no_value_and_is_named_by_its_id() {
    let entries = [
        json!({"id": "national_id", "kind": "note", "path": "Private/National ID", "private": true, "text": "123-45-6789"}),
        json!({"id": "with-dash", "kind": "note", "path": "Private/Bad key", "private": true}),
    ];
    let memory = load(&entries, Path::new("/nowhere"));
    assert_eq!(memory.vault.fields.len(), 1);
    let field = &memory.vault.fields[0];
    assert_eq!(
        (field.key.as_str(), field.policy, field.sensitive),
        ("national_id", Policy::Ask, true)
    );
    assert!(field.value.is_empty());
    let block = memory.vault.prompt_block();
    assert!(
        block.contains("- Private/National ID [national_id]: the person is asked first, each run"),
        "{block}"
    );
    assert!(!block.contains("123-45-6789"));
}

#[test]
fn every_open_note_is_shown_whole_in_the_order_of_its_path() {
    let long = "word ".repeat(1_000);
    let entries = [
        json!({"id": "b", "kind": "note", "path": "details/Phone", "text": "+1 415 555 0132"}),
        json!({"id": "a", "kind": "note", "path": "Cover letter", "text": long}),
        json!({"id": "j", "kind": "note", "path": "Empty", "text": "   "}),
    ];
    let memory = load(&entries, Path::new("/nowhere"));
    let shown: Vec<(&str, &str)> = memory
        .vault
        .fields
        .iter()
        .map(|f| (f.label.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Cover letter", long.trim()),
            ("details/Phone", "+1 415 555 0132")
        ]
    );
}

#[test]
fn copies_and_formats_of_one_document_are_one_and_one_star_stays() {
    let mut docx = file("f1", "Resume/Go/Jane Doe.docx", "d1", "Go résumé");
    docx.star = true;
    let pdf = file("f2", "Resume/Go/Jane Doe.pdf", "p1", "");
    let mut java = file("f3", "Resume/Java/Jane Doe.pdf", "p2", "Java résumé");
    java.star = true;
    let image = file("f4", "Resume/Java/Jane Doe.png", "i1", "");
    let mut copy = file("f5", "Resume copy/Java/Jane Doe.pdf", "p2", "");
    copy.lock = true;
    let documents = documents(vec![java, docx, copy, image, pdf]);
    let names: Vec<(&str, &str, bool, bool)> = documents
        .iter()
        .map(|d| (d.file.id.as_str(), d.memo.as_str(), d.star, d.lock))
        .collect();
    assert_eq!(
        names,
        [
            ("f2", "Go résumé", true, false),
            ("f3", "Java résumé", false, true)
        ]
    );
    let (resources, paths) = resources(&documents);
    assert_eq!(resources.iter().filter(|r| r.default).count(), 1);
    assert!(resources.iter().all(|r| r.bytes.is_empty()));
    assert_eq!(
        paths[0],
        (
            "f2".to_owned(),
            PathBuf::from("/vault/Resume/Go/Jane Doe.pdf")
        )
    );
}

/// Eighty stack folders, each with the same résumé as a pdf and as a docx: listed to the model
/// within the budget, each file named by its path.
#[test]
fn eighty_documents_of_the_same_name_are_listed_within_the_budget() {
    let mut files = Vec::new();
    for i in 0..80 {
        let stack = format!("Stack {i:02} + Framework {}", (i * 7) % 13);
        for ext in ["docx", "pdf"] {
            let memo = if ext == "pdf" {
                format!(
                    "Backend résumé for the {stack} stack: eight years, payments and infrastructure, English."
                )
            } else {
                String::new()
            };
            files.push(file(
                &format!("f{i:02}{ext}"),
                &format!("Resume - Stanley/{stack}/Stanley Wang.{ext}"),
                &format!("{i}{ext}"),
                &memo,
            ));
        }
    }
    let documents = documents(files);
    assert_eq!(documents.len(), 80);
    let (resources, paths) = resources(&documents);
    assert!(paths.iter().all(|(id, _)| id.ends_with("pdf")));
    let section = sid_harness::prompt::files_section(&resources);
    assert!(section.len() <= sid_harness::prompt::FILES_BUDGET);
    assert_eq!(section.lines().count(), 80);
    assert!(
        section.lines().all(|line| line.contains("eight years")),
        "{section}"
    );
}

#[test]
fn a_vault_not_moved_yet_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resumes")).unwrap();
    fs::write(dir.path().join("resumes/a.pdf"), b"%PDF a").unwrap();
    fs::write(dir.path().join("resumes/b.pdf"), b"%PDF b").unwrap();
    fs::write(
        dir.path().join("vault.json"),
        r#"{"version": 1,
            "profile": [
                {"key": "first_name", "label": "First name", "value": "Jane", "policy": "fill"},
                {"key": "national_id", "value": "should-not-be-here", "policy": "ask", "sensitive": true},
                {"key": "Bad Key", "value": "y"}
            ],
            "resumes": [
                {"id": "cv-b", "file": "resumes/b.pdf", "title": "Frontend", "tags": ["frontend", " english "]},
                {"id": "cv-a", "file": "resumes/a.pdf", "title": "Backend", "default": true},
                {"id": "cv-c", "file": "resumes/missing.pdf"}
            ],
            "answers": [{"id": "why-remote", "text": "  I focus best at home.  "}]}"#,
    )
    .unwrap();
    let run = read(dir.path());
    let keys: Vec<&str> = run.vault.fields.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["first_name", "national_id"]);
    assert_eq!(run.vault.fields[1].label, "national id");
    assert!(run.vault.fields[1].value.is_empty());
    assert_eq!(run.vault.answers[0].title, "why remote");
    let listed: Vec<(&str, &str)> = run
        .resources
        .iter()
        .map(|r| (r.id.as_str(), r.description.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            ("cv-a", "Backend"),
            ("cv-b", "Frontend (tags: frontend, english)")
        ]
    );
    assert_eq!(
        run.file_for(""),
        Some(dir.path().join("resumes/a.pdf").as_path())
    );
    assert!(read(&dir.path().join("nowhere")).vault.is_empty());
}

#[test]
fn what_the_page_reports_of_a_typed_secret_is_taken_out_and_pictures_are_not_touched() {
    let secrets = Secrets::default();
    secrets.set(BTreeMap::from([
        ("national_id".to_owned(), "123-45-6789".to_owned()),
        ("short".to_owned(), "ab".to_owned()),
    ]));
    let mut observation = Observation {
        screenshot: "data:image/png;base64,MTIzLTQ1LTY3ODk=".into(),
        url: "https://jobs.test/apply?ref=123-45-6789".into(),
        focus: Some(Focus {
            tag: "input".into(),
            label: "National ID".into(),
            value: "123-45-6789".into(),
            ..Default::default()
        }),
        notes: vec!["The field shows 123-45-6789 now.".into()],
        page: Some(PageMap {
            nodes: vec![
                PageNode {
                    id: 3,
                    role: "textbox".into(),
                    name: "National ID".into(),
                    value: "123-45-6789".into(),
                    ..Default::default()
                },
                PageNode {
                    id: 4,
                    role: "text".into(),
                    name: "A label about abc".into(),
                    ..Default::default()
                },
            ],
        }),
        ..Default::default()
    };
    secrets.scrub(&mut observation);
    assert!(
        !serde_json::to_string(&observation)
            .unwrap()
            .contains("123-45-6789")
    );
    assert_eq!(observation.focus.as_ref().unwrap().value, PRIVATE);
    assert_eq!(
        observation.page.as_ref().unwrap().nodes[1].name,
        "A label about abc"
    );
    assert_eq!(
        observation.screenshot,
        "data:image/png;base64,MTIzLTQ1LTY3ODk="
    );
    let mut results = [ActionResult {
        id: "s1".into(),
        ok: true,
        detail: "typed 11 characters: 123-45-6789".into(),
        ..Default::default()
    }];
    secrets.scrub_results(&mut results);
    assert_eq!(results[0].detail, "typed 11 characters: [private]");
    assert_eq!(format!("{secrets:?}"), "Secrets(2 held)");
}
