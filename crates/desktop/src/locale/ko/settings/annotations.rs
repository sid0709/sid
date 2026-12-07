//! Korean for the highlights of a page: the page menu's items, the Highlights page and its status
//! line, in the words Chrome, Edge and Whale use.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The page menu.
        "Highlight Selection" => "선택 영역 강조 표시",
        "Yellow" => "노란색",
        "Green" => "초록색",
        "Blue" => "파란색",
        "Pink" => "분홍색",
        "Highlight with a Note…" => "메모와 함께 강조 표시…",
        "Show Highlights" => "강조 표시 보기",
        // The page.
        "Highlights" => "강조 표시",
        "Text you highlighted on pages, with your notes." => {
            "페이지에서 강조 표시한 텍스트와 메모입니다."
        }
        "Highlights are not kept in a private window" => {
            "시크릿 창에서는 강조 표시가 저장되지 않습니다"
        }
        "What is highlighted there would be lost when the window closes. Use a regular window." => {
            "여기에서 강조 표시한 내용은 창을 닫으면 사라집니다. 일반 창을 사용하세요."
        }
        "No highlights yet" => "아직 강조 표시가 없습니다",
        "Select text on a page, right-click it and choose Highlight Selection." => {
            "페이지에서 텍스트를 선택하고 마우스 오른쪽 버튼으로 클릭한 다음 선택 영역 강조 표시를 선택하세요."
        }
        "Every highlight" => "모든 강조 표시",
        "Write them to a Markdown file, or copy them as text." => {
            "Markdown 파일로 저장하거나 텍스트로 복사합니다."
        }
        "{} highlight" => "강조 표시 {}개",
        "{} highlights" => "강조 표시 {}개",
        "Delete all" => "모두 삭제",
        "Delete every highlight on this page?" => "이 페이지의 모든 강조 표시를 삭제할까요?",
        "Go to the highlight" => "강조 표시로 이동",
        "Edit this highlight" => "이 강조 표시 수정",
        "Color" => "색상",
        "Note" => "메모",
        "Write a note" => "메모 작성",
        "Save" => "저장",
        // The status line.
        "Highlights updated." => "강조 표시를 업데이트했습니다.",
        "The highlights changed meanwhile: nothing was done." => {
            "그 사이 강조 표시가 변경되어 아무 작업도 하지 않았습니다."
        }
        "The highlights are on the clipboard as Markdown." => {
            "강조 표시를 Markdown으로 클립보드에 복사했습니다."
        }
        _ => return None,
    })
}

/// The Korean for a message of the status line that has a path or a reason in it.
pub(super) fn message(english: &str) -> Option<String> {
    const PATTERNS: &[(&str, &str, &str)] = &[
        (
            "Highlights exported to ",
            ".",
            "강조 표시를 {}(으)로 내보냈습니다.",
        ),
        (
            "The highlights could not be exported: ",
            "",
            "강조 표시를 내보낼 수 없습니다: {}",
        ),
    ];
    PATTERNS.iter().find_map(|(start, end, korean)| {
        let middle = english.strip_prefix(start)?.strip_suffix(end)?;
        Some(korean.replace("{}", middle))
    })
}
