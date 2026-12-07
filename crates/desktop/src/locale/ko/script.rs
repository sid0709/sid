//! Korean for the text Settings' scripts write into their pages: button and menu labels,
//! placeholders, empty states, progress and error lines, tooltips, and the texts of dialogs.
//!
//! The scripts (`pages/settings/**.js`) are written in English, so when the pages are made in
//! Korean their source is changed first: each pair below is the content of one JavaScript string
//! literal, copied from the source exactly as it is written (a `${title}` stays as it is, a text
//! built with `+` is listed piece by piece), and its Korean. The Korean has no quote, backslash or
//! line break (it goes between the same quotes) and keeps every `${...}` of its English, in the
//! order the sentence needs.
//!
//! Only what a person reads is listed. What a script compares or sends is never listed (the kinds
//! `text`, `image` and `file` a model reads, `on` and `off`, the names of operations): changing
//! those would break the page. Words the Rust side draws are in `settings`, and what the model
//! catalog, the vault or the window send is translated where it is made.

/// The English content of a script's string literal, and its Korean.
pub(super) const WORDS: &[(&str, &str)] = &[
    // read_aloud.js (a page's menu item Read Aloud): the bar and its alerts. "Stop" is below.
    (
        "Reading aloud is not available in this build.",
        "이 빌드에서는 소리 내어 읽기를 사용할 수 없습니다.",
    ),
    (
        "There is no text on this page to read aloud.",
        "이 페이지에는 소리 내어 읽을 텍스트가 없습니다.",
    ),
    ("Reading aloud", "소리 내어 읽는 중"),
    ("Pause", "일시정지"),
    ("Resume", "계속"),
    (
        "The page could not be read aloud (",
        "페이지를 소리 내어 읽을 수 없습니다 (",
    ),
    // agent.js: the model key, its removal question, the model list and its details.
    (
        "Sid answered ${response.status}.",
        "Sid가 ${response.status} 응답을 보냈습니다.",
    ),
    ("Remove the ${title} key", "${title} 키 삭제"),
    (
        "Paste a new ${title} key to replace it",
        "교체할 새 ${title} 키를 붙여넣으세요",
    ),
    ("Paste your ${title} key", "${title} 키를 붙여넣으세요"),
    ("Checking…", "확인 중…"),
    ("Check and Keep", "확인 후 저장"),
    (
        "The key is checked with ${title} once, then kept in Sid's .env file on this ${machine}, where the agent reads it. Nothing goes to a server of Sid's.",
        "키는 ${title}에서 한 번 확인한 뒤, 에이전트가 읽는 이 ${machine}의 Sid .env 파일에 저장됩니다. Sid의 서버로는 아무것도 전송되지 않습니다.",
    ),
    ("Remove the ${title} key?", "${title} 키를 삭제할까요?"),
    (
        "It is taken out of Sid's .env file. ${title} shows a key only once, so keep a copy if you will want it again.",
        "키가 Sid의 .env 파일에서 삭제됩니다. ${title}에서는 키를 한 번만 볼 수 있으므로, 나중에 다시 필요하면 사본을 보관해 두세요.",
    ),
    (
        "Search ${catalog.models.length} models",
        "모델 ${catalog.models.length}개 검색",
    ),
    ("${shown.length} shown", "${shown.length}개 표시됨"),
    (
        "Showing the last list fetched: ",
        "마지막으로 가져온 목록을 표시합니다: ",
    ),
    (
        "Could not load the models: ",
        "모델을 불러오지 못했습니다: ",
    ),
    (
        "Use “${typed}” as the model id",
        "모델 ID로 “${typed}” 사용",
    ),
    (
        "Not in OpenRouter's list as loaded, so nothing is known about it. It is passed to OpenRouter as typed.",
        "불러온 OpenRouter 목록에 없으므로 알려진 정보가 없습니다. 입력한 그대로 OpenRouter에 전달됩니다.",
    ),
    (
        "This model does not read images, and the agent sends it a screenshot every step.",
        "이 모델은 이미지를 읽지 못하는데, 에이전트는 매 단계마다 스크린샷을 보냅니다.",
    ),
    ("Reads", "입력 형식"),
    ("Writes", "출력 형식"),
    ("Context", "컨텍스트"),
    ("Max output", "최대 출력"),
    ("Reasoning", "추론"),
    ("Tools", "도구"),
    ("yes", "예"),
    ("no", "아니요"),
    ("JSON output", "JSON 출력"),
    ("Price", "가격"),
    // vault/setup.js: what the Memory Vault page says of the vault.
    (
        "What the agent may draw on for you in the “${profile}” profile. Every profile keeps a vault of its own, so what is kept here is never seen by the agent in another profile’s windows. Paste text as a note, or import files and whole folders: a file keeps its folder and its name, so a form is handed “Stanley Wang.pdf”, not a renamed copy. The agent reads a note’s words and each file’s path and memo (one line on what the file is, which it chooses the file by). It never reads inside a file. Analyze writes the memos for you.",
        "에이전트가 “${profile}” 프로필에서 작업할 때 참고할 수 있는 자료입니다. 프로필마다 보관함이 따로 있으므로, 여기에 보관된 내용은 다른 프로필의 창에서는 에이전트에게 보이지 않습니다. 텍스트는 메모로 붙여넣고, 파일과 폴더는 통째로 가져올 수 있습니다. 파일은 폴더와 이름이 그대로 유지되므로, 양식에는 이름이 바뀐 사본이 아니라 “Stanley Wang.pdf”가 전달됩니다. 에이전트는 메모의 내용과 각 파일의 경로 및 설명(파일이 무엇인지 한 줄로 적은 글로, 에이전트가 파일을 고를 때 이를 참고합니다)을 읽으며, 파일 안의 내용은 읽지 않습니다. 설명은 분석 기능이 대신 작성해 줍니다.",
    ),
    // vault/rows.js: the list, its rows, their tooltips and the progress line.
    ("Stop", "중지"),
    ("OK", "확인"),
    // `counted` puts an `s` after a word, which Korean has no use for: the line is made whole.
    (
        "${counted(state.files, 'file')}, ${counted(state.notes, 'note')}",
        "파일 ${state.files}개, 메모 ${state.notes}개",
    ),
    (
        "Nothing here yet. Add a note, import files or a folder, or drop them on this card.",
        "아직 아무것도 없습니다. 메모를 추가하거나, 파일이나 폴더를 가져오거나, 이 카드에 끌어다 놓으세요.",
    ),
    (
        "Nothing matches “${query.value}”.",
        "“${query.value}”에 해당하는 항목이 없습니다.",
    ),
    (
        "Files whose memo Analyze wrote",
        "분석 기능이 설명을 작성한 파일",
    ),
    (
        "Remove this folder and everything in it from the vault",
        "이 폴더와 그 안의 모든 항목을 보관함에서 삭제",
    ),
    (
        "No memo yet. Type one line on what this file is.",
        "아직 설명이 없습니다. 이 파일이 무엇인지 한 줄로 입력하세요.",
    ),
    ("Memo", "설명"),
    ("Analyzed", "분석됨"),
    (
        "This memo was written by Analyze. Edit it and it becomes yours.",
        "이 설명은 분석 기능이 작성했습니다. 수정하면 내가 쓴 설명이 됩니다.",
    ),
    (
        "The copy is missing from the vault’s folder. Remove this file and import it again.",
        "보관함 폴더에 사본이 없습니다. 이 파일을 삭제한 뒤 다시 가져오세요.",
    ),
    ("More", "더보기"),
    ("Edit this note", "이 메모 수정"),
    ("Remove this note", "이 메모 삭제"),
    ("1 item", "항목 1개"),
    ("${row.count} items", "항목 ${row.count}개"),
    ("${row.analyzed} analyzed", "${row.analyzed}개 분석됨"),
    (
        "The agent attaches this file when a page does not say which",
        "어떤 파일인지 페이지에 나와 있지 않을 때 에이전트가 이 파일을 첨부합니다",
    ),
    (
        "Make this the file the agent attaches when a page does not say which",
        "어떤 파일인지 페이지에 나와 있지 않을 때 에이전트가 첨부할 파일로 지정",
    ),
    (
        "Locked: the agent asks you in the chat before it attaches this file",
        "잠김: 에이전트가 이 파일을 첨부하기 전에 채팅에서 먼저 묻습니다",
    ),
    (
        "Lock this file: the agent asks you in the chat before it attaches it",
        "이 파일 잠그기: 에이전트가 첨부하기 전에 채팅에서 먼저 묻습니다",
    ),
    // vault/menus.js: the Import menu and a file's menu.
    ("Files…", "파일…"),
    ("Folder…", "폴더…"),
    ("From Another Profile", "다른 프로필에서"),
    ("Analyze again", "다시 분석"),
    ("Open", "열기"),
    ("Remove from the vault", "보관함에서 삭제"),
    // vault/dialogs.js: the questions and the note sheet.
    ("Cancel", "취소"),
    (
        "Remove “${folder}” from the vault?",
        "“${folder}” 폴더를 보관함에서 삭제할까요?",
    ),
    (
        "The ${count} items in it, and the copies of its files that the vault keeps. The files where they came from are not touched.",
        "폴더 안의 항목 ${count}개와, 보관함이 보관 중인 해당 파일의 사본이 삭제됩니다. 가져온 원본 파일은 그대로 유지됩니다.",
    ),
    ("Remove", "삭제"),
    ("Edit note", "메모 수정"),
    ("New note", "새 메모"),
    (
        "Name. A / puts it in a folder, like Answers/Why remote",
        "이름. /를 쓰면 폴더에 넣을 수 있습니다. 예: 답변/원격 근무 이유",
    ),
    (
        "Private: the agent never reads it, and asks you before it types it",
        "비공개: 에이전트가 읽지 않으며, 입력하기 전에 먼저 물어봅니다",
    ),
    (
        "Saved in the Keychain. Type to replace it.",
        "키체인에 저장되어 있습니다. 바꾸려면 입력하세요.",
    ),
    (
        "The value, kept in the macOS Keychain",
        "macOS 키체인에 보관될 값",
    ),
    ("Note", "메모"),
    ("Save", "저장"),
    // find.js: the results of the search in Settings. The heading and the empty answer are made of
    // pieces, and the Korean is cut to fit between them: 3개 섹션 일치: “글꼴”, and “글꼴”에 해당하는
    // 설정이 없습니다. The piece before the query opens the quote; the one after it closes it.
    ("Go to ", "이동: "),
    ("1 section matches", "1개 섹션 일치:"),
    (" sections match", "개 섹션 일치:"),
    (
        "Try another word, or look through the sections on the left.",
        "다른 단어로 검색하거나 왼쪽의 섹션을 둘러보세요.",
    ),
    ("No settings match “", "“"),
    ("”.", "”에 해당하는 설정이 없습니다."),
    // theme.js: the knobs of the tint editor.
    (
        "Color ${index + 1}. Use arrow keys to change the tint.",
        "색상 ${index + 1}. 방향키로 색조를 바꿀 수 있습니다.",
    ),
    // diagnostics/dino.js: the game's score line.
    ("Score ", "점수 "),
    (" · click to try again", " · 클릭하면 다시 시도합니다"),
    // diagnostics/graphics.js: what the graphics rows say when a renderer is not there.
    ("Unavailable", "사용할 수 없음"),
    ("Available", "사용 가능"),
    // settings.js, inplace.js and vault.js draw no text a person reads.
];

/// The Korean for the content of a script's string literal.
pub(super) fn word(english: &str) -> Option<&'static str> {
    WORDS
        .iter()
        .find(|(key, _)| *key == english)
        .map(|(_, korean)| *korean)
}

#[cfg(test)]
mod tests {
    use super::{WORDS, word};

    /// Every script of Settings: its own, the page scripts and the diagnostics'.
    const SCRIPTS: [&str; 13] = [
        include_str!("../../window/context_page/read_aloud.js"),
        include_str!("../../pages/settings.js"),
        include_str!("../../pages/settings/agent.js"),
        include_str!("../../pages/settings/find.js"),
        include_str!("../../pages/settings/inplace.js"),
        include_str!("../../pages/settings/theme.js"),
        include_str!("../../pages/settings/vault.js"),
        include_str!("../../pages/settings/vault/setup.js"),
        include_str!("../../pages/settings/vault/rows.js"),
        include_str!("../../pages/settings/vault/menus.js"),
        include_str!("../../pages/settings/vault/dialogs.js"),
        include_str!("../../pages/settings/diagnostics/dino.js"),
        include_str!("../../pages/settings/diagnostics/graphics.js"),
    ];

    /// Pairs whose Korean is made of other expressions than its English.
    const RESTRUCTURED: &[&str] =
        &["${counted(state.files, 'file')}, ${counted(state.notes, 'note')}"];

    /// The `${...}` expressions of a text, in the order they come.
    fn expressions(text: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            let mut depth = 0;
            let mut end = None;
            for (at, character) in rest[start..].char_indices() {
                match character {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(start + at + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            found.push(&rest[start..end]);
            rest = &rest[end..];
        }
        found
    }

    #[test]
    fn no_english_is_listed_twice() {
        for (at, (english, _)) in WORDS.iter().enumerate() {
            assert!(
                WORDS[..at].iter().all(|(earlier, _)| earlier != english),
                "{english:?} is listed twice"
            );
        }
    }

    #[test]
    fn korean_fits_between_the_quotes_of_its_string() {
        for (english, korean) in WORDS {
            assert!(!korean.is_empty(), "{english:?} has no Korean");
            for forbidden in ['\'', '"', '`', '\\', '\n', '\r'] {
                assert!(
                    !korean.contains(forbidden),
                    "the Korean of {english:?} has {forbidden:?}: {korean:?}"
                );
            }
        }
    }

    #[test]
    fn korean_keeps_the_expressions_of_its_english() {
        for (english, korean) in WORDS {
            if RESTRUCTURED.contains(english) {
                continue;
            }
            let mut wanted = expressions(english);
            let mut found = expressions(korean);
            wanted.sort_unstable();
            found.sort_unstable();
            assert_eq!(
                wanted, found,
                "the Korean of {english:?} has other ${{}} parts"
            );
        }
        for english in RESTRUCTURED {
            let korean = word(english).expect("a restructured pair is listed");
            assert!(korean.contains("${state.files}") && korean.contains("${state.notes}"));
        }
    }

    #[test]
    fn every_english_is_a_string_of_a_script() {
        let stale: Vec<_> = WORDS
            .iter()
            .map(|(english, _)| *english)
            .filter(|english| {
                !SCRIPTS.iter().any(|script| {
                    ['\'', '"', '`']
                        .into_iter()
                        .any(|quote| script.contains(&format!("{quote}{english}{quote}")))
                })
            })
            .collect();
        assert!(stale.is_empty(), "no script has a string for {stale:?}");
    }

    #[test]
    fn what_the_scripts_compare_stays_english() {
        // The model list tests a model's inputs against the kinds, and the panel switch sends on
        // and off: a script that is shown these in Korean no longer works.
        for logic in ["text", "image", "file", "audio", "video", "on", "off"] {
            assert!(word(logic).is_none(), "{logic:?} is compared, not shown");
        }
        // Nor is a string listed that a script is seen comparing or looking up somewhere.
        for (english, _) in WORDS {
            for script in SCRIPTS {
                for quote in ['\'', '"', '`'] {
                    for before in [
                        "=== ",
                        "!== ",
                        "== ",
                        "!= ",
                        ".includes(",
                        ".has(",
                        ".get(",
                        ".startsWith(",
                        ".endsWith(",
                        "case ",
                    ] {
                        let used = format!("{before}{quote}{english}{quote}");
                        assert!(!script.contains(&used), "a script compares {used}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_word_is_found_by_its_whole_english() {
        assert_eq!(word("Cancel"), Some("취소"));
        assert_eq!(word("Remove the ${title} key"), Some("${title} 키 삭제"));
        assert_eq!(word("Cance"), None);
        assert_eq!(word("Something new"), None);
    }
}
