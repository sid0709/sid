use super::*;
use crate::hash::sha256_hex;

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// A folder of stack folders, each holding the same name twice, and a hidden file.
fn layout(root: &Path, stacks: usize) -> PathBuf {
    let top = root.join("Resume - Stanley");
    for i in 0..stacks {
        let stack = format!("Stack {i:03} + C# + Angular");
        write(
            &top.join(&stack).join("Stanley Wang.docx"),
            format!("docx of {stack}").as_bytes(),
        );
        write(
            &top.join(&stack).join("Stanley Wang.pdf"),
            format!("%PDF of {stack}").as_bytes(),
        );
    }
    write(&top.join(".DS_Store"), b"litter");
    top
}

fn run(plan: &Plan, into: &Path) -> (ImportEvent, Vec<ImportEvent>) {
    let mut events = Vec::new();
    apply(plan, into, &AtomicBool::new(false), &mut |event| {
        events.push(event)
    });
    (events.pop().unwrap(), events)
}

fn totals(done: &ImportEvent) -> (usize, usize, usize, usize, usize) {
    match done {
        ImportEvent::Done {
            new,
            replaced,
            same,
            notes,
            skipped,
            ..
        } => (*new, *replaced, *same, *notes, *skipped),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_folder_keeps_its_name_and_a_second_import_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let top = layout(root.path(), 3);
    let into = root.path().join("vault-files");
    let first = plan(std::slice::from_ref(&top), &Limits::default()).unwrap();
    assert_eq!(
        (first.items.len(), first.hidden, first.skipped.len()),
        (6, 1, 0)
    );
    let (done, events) = run(&first, &into);
    assert_eq!(totals(&done), (6, 0, 0, 0, 1));
    assert!(events.iter().any(|event| matches!(event, ImportEvent::File { path, sha256, status: Status::New }
        if path == "Resume - Stanley/Stack 001 + C# + Angular/Stanley Wang.docx" && *sha256 == sha256_hex(b"docx of Stack 001 + C# + Angular"))));
    assert_eq!(
        totals(
            &run(
                &plan(std::slice::from_ref(&top), &Limits::default()).unwrap(),
                &into
            )
            .0
        ),
        (0, 0, 6, 0, 1)
    );
    write(
        &top.join("Stack 001 + C# + Angular/Stanley Wang.pdf"),
        b"%PDF newer",
    );
    assert_eq!(
        totals(&run(&plan(&[top], &Limits::default()).unwrap(), &into).0),
        (0, 1, 5, 0, 1)
    );
    assert_eq!(
        fs::read_dir(into.join("Resume - Stanley/Stack 000 + C# + Angular"))
            .unwrap()
            .count(),
        2
    );
}

#[cfg(unix)]
#[test]
fn what_a_folder_leaves_out_is_said() {
    let root = tempfile::tempdir().unwrap();
    let top = root.path().join("Docs");
    write(&top.join("keep.pdf"), b"%PDF");
    write(&top.join("Sub/Cover Letter.DOCX"), b"docx");
    write(&top.join(".hidden.pdf"), b"hidden");
    write(&top.join("~$lock.docx"), b"lock");
    write(&top.join("empty.pdf"), b"");
    write(&top.join("archive.zip"), b"zip");
    write(&top.join("big.pdf"), &vec![0u8; 2048]);
    write(&top.join("Thing.app/Contents/x.pdf"), b"x");
    std::os::unix::fs::symlink(top.join("keep.pdf"), top.join("alias.pdf")).unwrap();
    let limits = Limits {
        file_bytes: 1024,
        ..Limits::default()
    };
    let plan = plan(&[top], &limits).unwrap();
    let taken: Vec<&str> = plan.items.iter().map(|item| item.path.as_str()).collect();
    assert_eq!(taken, ["Docs/keep.pdf", "Docs/Sub/Cover Letter.DOCX"]);
    let why: std::collections::BTreeMap<&str, &str> = plan
        .skipped
        .iter()
        .map(|(p, w)| (p.as_str(), w.as_str()))
        .collect();
    assert_eq!(why["Docs/alias.pdf"], "a link");
    assert_eq!(why["Docs/Thing.app"], "a package");
    assert_eq!(why["Docs/archive.zip"], "not a document or an image");
    assert_eq!(why["Docs/empty.pdf"], "empty");
    assert_eq!(why["Docs/big.pdf"], "larger than 0 MB");
    assert_eq!(plan.hidden, 2);
}

#[test]
fn a_picked_file_is_taken_whatever_it_is_and_small_text_becomes_a_note() {
    let root = tempfile::tempdir().unwrap();
    write(&root.path().join("A/notes.pages"), b"pages");
    write(
        &root.path().join("A/about.txt"),
        "I work in the mornings.".as_bytes(),
    );
    write(&root.path().join("A/Jane.pdf"), b"%PDF");
    write(&root.path().join("B/Jane.pdf"), b"%PDF 2");
    let sources: Vec<PathBuf> = ["A/notes.pages", "A/about.txt", "A/Jane.pdf", "B/Jane.pdf"]
        .iter()
        .map(|p| root.path().join(p))
        .collect();
    let plan = plan(&sources, &Limits::default()).unwrap();
    let taken: Vec<(&str, bool)> = plan
        .items
        .iter()
        .map(|item| (item.path.as_str(), item.note.is_some()))
        .collect();
    assert_eq!(
        taken,
        [
            ("about.txt", true),
            ("Jane.pdf", false),
            ("notes.pages", false)
        ]
    );
    assert_eq!(
        plan.skipped,
        [(
            "Jane.pdf".to_owned(),
            "another file of this import has the same path".to_owned()
        )]
    );
    assert!(super::plan(&[root.path().join("nowhere")], &Limits::default()).is_err());
}

#[test]
fn too_much_is_refused_and_a_clash_is_skipped() {
    let root = tempfile::tempdir().unwrap();
    let top = layout(root.path(), 5);
    let few = Limits {
        files: 9,
        ..Limits::default()
    };
    assert!(
        plan(std::slice::from_ref(&top), &few)
            .unwrap_err()
            .contains("10 files is more than one import takes (9)")
    );
    let into = root.path().join("vault-files");
    fs::create_dir_all(into.join("Resume - Stanley/Stack 000 + C# + Angular/Stanley Wang.pdf"))
        .unwrap();
    write(
        &into.join("Resume - Stanley/Stack 001 + C# + Angular"),
        b"a file",
    );
    let (done, events) = run(&plan(&[top], &Limits::default()).unwrap(), &into);
    assert_eq!(totals(&done), (7, 0, 0, 0, 4));
    assert!(events.iter().any(|e| matches!(e, ImportEvent::Skipped { reason, .. } if reason == "a folder of the vault has this path")));
    assert!(events.iter().any(|e| matches!(e, ImportEvent::Skipped { reason, .. } if reason == "a file of the vault is where this folder would be")));
}
