pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The greeting, the clock and the date.
        "Good morning" => "좋은 아침입니다",
        "Good afternoon" => "좋은 오후입니다",
        "Good evening" => "좋은 저녁입니다",
        "Good morning, {}" => "{}님, 좋은 아침입니다",
        "Good afternoon, {}" => "{}님, 좋은 오후입니다",
        "Good evening, {}" => "{}님, 좋은 저녁입니다",
        "AM" => "오전",
        "PM" => "오후",
        // Month, day and weekday, as `12월 5일 토요일`.
        "{0}/{1} {2}" => "{0}월 {1}일 {2}",
        "Monday" => "월요일",
        "Tuesday" => "화요일",
        "Wednesday" => "수요일",
        "Thursday" => "목요일",
        "Friday" => "금요일",
        "Saturday" => "토요일",
        "Sunday" => "일요일",
        // The search box, Search | Ask the agent and the shortcut tiles.
        "Search or enter an address" => "검색하거나 주소 입력",
        "Ask the agent" => "에이전트에게 묻기",
        "Ask the agent, or give it a task" => "에이전트에게 묻거나 작업을 맡기세요",
        "Search" => "검색",
        "Pick up where you left off" => "이어서 보기",
        "Add" => "추가",
        // Ready for the window's own address bar and the popup of the Add tile, which other
        // files draw.
        "Search or enter address" => "검색하거나 주소 입력",
        "Add a Shortcut" => "바로가기 추가",
        "Add Address" => "주소 추가",
        // The panel that customizes the start page, and its colorways.
        "Start Page" => "시작 페이지",
        "Customize" => "맞춤 설정",
        "Orange" => "주황색",
        "Time" => "시간",
        "Date and greeting" => "날짜 및 인사말",
        "Shortcuts" => "바로가기",
        "Colorway" => "색상 테마",
        "Replay the opening" => "시작 애니메이션 다시 재생",
        // The colorways and the motions, as the Settings page names them.
        "Solar" => "솔라",
        "Lunar" => "루나",
        "Aurora" => "오로라",
        "Nebula" => "네뷸라",
        "Cinematic" => "시네마틱",
        "Quick" => "빠르게",
        "Still" => "정지",
        // The empty side of a split view, and a page whose process ended.
        "Enter an address" => "주소 입력",
        "This page stopped working" => "이 페이지가 작동을 멈췄습니다",
        "Its process ended unexpectedly. Other tabs are not affected." => {
            "이 페이지의 프로세스가 예기치 않게 종료되었습니다. 다른 탭은 영향을 받지 않습니다."
        }
        _ => return None,
    })
}
