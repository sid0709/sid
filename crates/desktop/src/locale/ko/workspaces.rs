//! Korean for the workspaces' own screens: taking one away, choosing its icon, and naming it where
//! its name is drawn.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Remove the workspace “{}”?" => "작업 공간 “{}”을(를) 제거할까요?",
        "Its tabs are not closed: they move to {}." => "탭은 닫히지 않고 {}(으)로 이동합니다.",
        "Workspaces" => "작업 공간",
        "New Workspace…" => "새 작업 공간…",
        "Choose an icon" => "아이콘 선택",
        "Use the default icon" => "기본 아이콘 사용",
        "Change Icon" => "아이콘 변경",
        "Workspace name" => "작업 공간 이름",
        _ => return None,
    })
}
