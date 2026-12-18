//! Korean for the strip of tabs, the toolbar and the sidebar of vertical tabs as the canvas draws
//! them: the words of the agent's button and card, the button of all bookmarks, and the list.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "All bookmarks" => "모든 북마크",
        "Needs you" => "확인 필요",
        "Hide the agent" => "에이전트 숨기기",
        "Open the agent" => "에이전트 열기",
        "Space options" => "스페이스 옵션",
        "Tidy" => "정리",
        "Sort today's tabs into groups" => "오늘의 탭을 그룹으로 정리",
        "Earlier" => "이전",
        "About this tab, or a task with steps" => "이 탭이나 여러 단계의 작업에 대해",
        "Asks before changing your things" => "내 항목을 바꾸기 전에 먼저 물어봅니다",
        _ => return None,
    })
}
