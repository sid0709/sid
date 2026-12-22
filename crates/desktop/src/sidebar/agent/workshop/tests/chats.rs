//! The harness's own tool on the files of a chat, with the programs run by this Mac.

use std::{fs, sync::Mutex};

use serde_json::{Value, json};
use sid_harness::work::{Origin, Workspace, code::Code};

use super::{super::programs, desk};

/// A chat with a table the person handed over, and the programs a run writes for it.
struct Chat {
    folder: tempfile::TempDir,
    workspace: Workspace,
    last: Mutex<String>,
}

impl Chat {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(folder.path().join("chat"));
        let table = folder.path().join("sales.csv");
        fs::write(&table, "city,units\nLyon,3\nPorto,4\nGdansk,5\n").unwrap();
        workspace.give(&table).unwrap();
        Self {
            folder,
            workspace,
            last: Mutex::default(),
        }
    }

    fn python(&self, arguments: Value) -> String {
        Code {
            workspace: &self.workspace,
            shop: &desk(),
            stopped: &std::sync::Arc::default(),
            until: None,
            last: &self.last,
        }
        .call(&arguments)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.workspace.path(name).expect(name)).unwrap()
    }
}

#[test]
fn a_program_of_the_agents_works_on_the_files_of_the_chat() {
    if programs::offers().is_none() {
        eprintln!("This Mac has no Python that runs programs: nothing was tried.");
        return;
    }
    let chat = Chat::new();
    let said = chat.python(json!({"code": "import csv\nrows = list(csv.DictReader(open('sales.csv')))\ntotal = sum(int(row['units']) for row in rows)\nopen('report.html', 'w').write(f'<h1>{total} units</h1>')\nopen('sales.csv', 'a').write(f'all,{total}\\n')\nprint('total', total)\n"}));
    assert!(said.contains("total 12"), "{said}");
    assert_eq!(chat.read("report.html"), "<h1>12 units</h1>");
    // The person's own table stays as they gave it, and the changed one is a file beside it.
    assert_eq!(chat.read("sales.csv").lines().count(), 4);
    let changed: Vec<_> = chat
        .workspace
        .files()
        .into_iter()
        .filter(|file| file.origin == Origin::Made && file.name.ends_with(".csv"))
        .collect();
    assert_eq!(changed.len(), 1, "{said}");
    assert!(chat.read(&changed[0].name).ends_with("all,12\n"));
    assert_eq!(fs::read_dir(chat.folder.path()).unwrap().count(), 2);
}

#[test]
fn an_error_comes_back_and_the_program_runs_once_it_is_put_right() {
    if programs::offers().is_none() {
        return;
    }
    let chat = Chat::new();
    let said = chat.python(json!({"code": "print(open('sale.csv').readline())"}));
    assert!(
        said.contains("FileNotFoundError") && said.contains("line 1"),
        "{said}"
    );
    let said = chat.python(json!({"old": "sale.csv", "new": "sales.csv"}));
    assert!(said.contains("city,units"), "{said}");
}
