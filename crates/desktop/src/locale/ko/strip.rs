//! Korean for the strip of tabs, the toolbar and the sidebar of vertical tabs as the canvas draws
//! them: the words of the agent's button and card, the button of all bookmarks, and the list.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "All bookmarks" => "모든 북마크",
        "Needs you" => "확인 필요",
        "Idle" => "대기",
        "Stuck" => "막힘",
        "You have the tab until you give it back" => "돌려줄 때까지 탭을 직접 다룹니다",
        "Stopped on a problem" => "문제가 생겨 멈췄습니다",
        "Hide the agent" => "에이전트 숨기기",
        "Open the agent" => "에이전트 열기",
        "Space options" => "스페이스 옵션",
        "Tidy" => "정리",
        // A group made by holding a dragged tab over another (`tab_drag/live`).
        "Group" => "그룹",
        "Sort today's tabs into groups" => "오늘의 탭을 그룹으로 정리",
        "Earlier" => "이전",
        "About this tab, or a task with steps" => "이 탭이나 여러 단계의 작업에 대해",
        "Asks before changing your things" => "내 항목을 바꾸기 전에 먼저 물어봅니다",
        "Can read and change this page on {}" => "{}의 이 페이지를 읽고 변경할 수 있음",
        "Manage extensions" => "확장 프로그램 관리",
        "Find more extensions" => "확장 프로그램 더 찾기",
        "Turn off vertical tabs" => "세로 탭 끄기",
        "Turn on vertical tabs" => "세로 탭 켜기",
        "Organize tabs" => "탭 정리",
        "Groups today’s tabs by topic" => "오늘의 탭을 주제별로 묶습니다",
        "Manage spaces" => "스페이스 관리",
        "{} spaces" => "스페이스 {}개",
        "{} tabs" => "탭 {}개",
        "Current" => "현재",
        "Start page" => "시작 페이지",
        "No tabs open." => "열린 탭이 없습니다.",
        "No open tabs match." => "일치하는 열린 탭이 없습니다.",
        "Nothing closed yet." => "아직 닫은 탭이 없습니다.",
        "Nothing closed matches." => "일치하는 닫은 탭이 없습니다.",
        "Add Tabs to New Split View" => "새 분할 화면에 탭 추가",
        "Swap Split View Sides" => "분할 화면 좌우 바꾸기",
        "Open in split view" => "분할 화면으로 열기",
        _ => return None,
    })
}
