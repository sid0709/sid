//! Korean for the command bar the address opens (`chrome/popup/command_bar.rs`): its field's
//! words, the names of its groups, the rows it offers and what each does.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Search tabs, the web, or type an address" => "탭 검색, 웹 검색 또는 주소 입력",
        "↑ ↓ to move" => "↑ ↓ 이동",
        "↵ to open" => "↵ 열기",
        "esc to close" => "esc 닫기",
        "Go" => "이동",
        "Answer" => "답변",
        "Tabs in {}" => "{}의 탭",
        "Actions" => "작업",
        "Switch to tab" => "탭으로 전환",
        "This tab" => "현재 탭",
        "Layout" => "레이아웃",
        "Workspace" => "작업 공간",
        "Bookmark" => "북마크",
        "Open {}" => "{} 열기",
        "Open {} in a new tab" => "새 탭에서 {} 열기",
        "Search {} for “{}”" => "{}에서 “{}” 검색",
        "Search in a new tab" => "새 탭에서 검색",
        "Ask the agent: “{}”" => "에이전트에게 묻기: “{}”",
        "Hide the agent" => "에이전트 숨기기",
        "Full Agent mode" => "풀 에이전트 모드",
        "Switch to horizontal tabs" => "가로 탭으로 전환",
        "Switch to vertical tabs" => "세로 탭으로 전환",
        "Go to {}" => "{}(으)로 이동",
        "New workspace" => "새 작업 공간",
        _ => return None,
    })
}
