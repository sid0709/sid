use super::*;

/// `CommandLineToArgvW` for arguments after the program name, written out from its documented
/// rules, so that `command_line` can be checked by a round trip.
fn split(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut arguments = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        while index < chars.len() && matches!(chars[index], ' ' | '\t') {
            index += 1;
        }
        if index >= chars.len() {
            break;
        }
        let mut argument = String::new();
        let mut quoted = false;
        while index < chars.len() {
            let mut backslashes = 0;
            while index < chars.len() && chars[index] == '\\' {
                backslashes += 1;
                index += 1;
            }
            if index < chars.len() && chars[index] == '"' {
                argument.extend(std::iter::repeat_n('\\', backslashes / 2));
                if backslashes % 2 == 1 {
                    argument.push('"');
                } else {
                    quoted = !quoted;
                }
                index += 1;
                continue;
            }
            argument.extend(std::iter::repeat_n('\\', backslashes));
            if index >= chars.len() {
                break;
            }
            if !quoted && matches!(chars[index], ' ' | '\t') {
                break;
            }
            argument.push(chars[index]);
            index += 1;
        }
        arguments.push(argument);
    }
    arguments
}

#[test]
fn plain_arguments_are_left_alone() {
    assert_eq!(command_line(&[]), "");
    assert_eq!(command_line(&["--new-window"]), "--new-window");
    assert_eq!(
        command_line(&["--new-private-window", "https://example.com/a?b=c&d=e"]),
        "--new-private-window https://example.com/a?b=c&d=e"
    );
    assert_eq!(command_line(&["%1"]), "%1");
}

#[test]
fn awkward_arguments_are_quoted() {
    assert_eq!(command_line(&[""]), "\"\"");
    assert_eq!(command_line(&["a b"]), "\"a b\"");
    assert_eq!(command_line(&["a\tb"]), "\"a\tb\"");
    assert_eq!(command_line(&["say \"hi\""]), "\"say \\\"hi\\\"\"");
    // Backslashes matter only before a quote.
    assert_eq!(command_line(&[r"C:\a\b"]), r"C:\a\b");
    assert_eq!(command_line(&[r"C:\a b\"]), r#""C:\a b\\""#);
    assert_eq!(command_line(&[r#"a\"b"#]), r#""a\\\"b""#);
    assert_eq!(
        command_line(&[r"\\server\share dir\"]),
        r#""\\server\share dir\\""#
    );
}

#[test]
fn what_is_quoted_splits_back_into_the_same_arguments() {
    let cases: &[&[&str]] = &[
        &["--new-window"],
        &[
            "a", "b c", "", "d\"e", "f\\", "g\\\\", "h \\\"", "\\\\\"", "tail \\",
        ],
        &[r"C:\Program Files\Sid\SID.exe", "--flag=\"x y\""],
        &[
            "https://example.com/path with space?q=\"1\"",
            "\u{3b3c}\u{3b3d} \u{ac00}",
        ],
        &["\"", "\"\"", "\\\"\\\"", " ", "  ", "\t"],
        &["a", "", "", "b"],
    ];
    for case in cases {
        let line = command_line(case);
        let back = split(&line);
        assert_eq!(&back, case, "{line:?}");
    }
}

#[test]
fn every_combination_of_awkward_characters_round_trips() {
    let alphabet = ['a', ' ', '"', '\\', '\t'];
    let mut checked = 0;
    for length in 0..=5_u32 {
        for number in 0..5_usize.pow(length) {
            let mut rest = number;
            let argument: String = (0..length)
                .map(|_| {
                    let character = alphabet[rest % 5];
                    rest /= 5;
                    character
                })
                .collect();
            let line = command_line(&[&argument, "end"]);
            assert_eq!(
                split(&line),
                [argument.clone(), "end".to_owned()],
                "{argument:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 3000);
}

fn page(title: &str, url: &str) -> Recent {
    Recent {
        title: title.into(),
        url: url.into(),
    }
}

#[test]
fn only_web_and_file_addresses_are_launched() {
    let list = JumpList {
        recent: vec![
            page("a", "https://example.com/"),
            page("b", "HTTP://example.org/x"),
            page("c", "file:///C:/docs/a.html"),
            page("d", "javascript:alert(1)"),
            page("e", "data:text/html,hi"),
            page("f", "sid://settings"),
            page("g", "--new-window"),
            page("h", "https://"),
            page("i", "https://exa mple.com/"),
            page("j", "https://example.com/\nx"),
            page("k", &format!("https://example.com/{}", "a".repeat(MAX_URL))),
        ],
        ..JumpList::default()
    };
    let urls: Vec<_> = normalize(&list, 50)
        .recent
        .into_iter()
        .map(|page| page.url)
        .collect();
    assert_eq!(
        urls,
        [
            "https://example.com/",
            "HTTP://example.org/x",
            "file:///C:/docs/a.html"
        ]
    );
}

#[test]
fn recent_pages_are_unique_capped_and_titled() {
    let list = JumpList {
        recent_title: "  ".into(),
        recent: vec![
            page("One", "https://one.example/"),
            page("One again", " https://one.example/ "),
            page("", "https://two.example/"),
            page("Three", "https://three.example/"),
        ],
        ..JumpList::default()
    };
    let normal = normalize(&list, 2);
    assert_eq!(normal.recent_title, "Recently closed");
    assert_eq!(
        normal.recent,
        [
            page("One", "https://one.example/"),
            page("https://two.example/", "https://two.example/")
        ]
    );
    assert!(normalize(&list, 0).recent.is_empty());
}

#[test]
fn titles_are_clipped_and_tasks_need_one() {
    let long = "w".repeat(500);
    let list = JumpList {
        tasks: vec![
            Task {
                title: long.clone(),
                arguments: " --new-window ".into(),
                description: long.clone(),
            },
            Task {
                title: "   ".into(),
                arguments: "--x".into(),
                description: String::new(),
            },
        ],
        recent_title: long.clone(),
        recent: vec![page(&long, "https://example.com/")],
    };
    let normal = normalize(&list, 5);
    assert_eq!(normal.tasks.len(), 1);
    assert_eq!(normal.tasks[0].title.chars().count(), 120);
    assert_eq!(normal.tasks[0].description.chars().count(), 120);
    assert_eq!(normal.tasks[0].arguments, "--new-window");
    assert_eq!(normal.recent_title.chars().count(), 120);
    assert_eq!(normal.recent[0].title.chars().count(), 120);
}

#[test]
fn clipping_never_splits_a_character() {
    let text = "\u{1f600}".repeat(200);
    let list = JumpList {
        tasks: vec![Task {
            title: text,
            ..Task::default()
        }],
        ..JumpList::default()
    };
    let title = &normalize(&list, 1).tasks[0].title;
    assert_eq!(title.chars().count(), 120);
    assert!(title.chars().all(|c| c == '\u{1f600}'));
}

#[test]
fn a_path_that_cannot_be_used_is_invalid() {
    assert!(matches!(
        set(Path::new(""), &JumpList::default()),
        Err(Error::Invalid(_))
    ));
}

#[cfg(not(windows))]
#[test]
fn other_systems_are_unsupported() {
    let exe = Path::new(r"C:\Sid\SID.exe");
    assert_eq!(set(exe, &JumpList::default()), Err(Error::Unsupported));
    assert_eq!(clear(), Err(Error::Unsupported));
}
