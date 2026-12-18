//! Korean for the task manager's dialog (`window/task_manager.rs`) and its rows, in the words of
//! Chrome's Korean task manager.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Tabs & extensions" => "탭 및 확장 프로그램",
        "Browser" => "브라우저",
        "All tasks" => "모든 작업",
        "Search tasks" => "작업 검색",
        "Task" => "작업",
        "Memory footprint" => "메모리 사용량",
        "CPU" => "CPU",
        "No tasks match." => "일치하는 작업이 없습니다.",
        "Waiting for Chromium tasks…" => "Chromium 작업을 기다리는 중…",
        "Not measured yet" => "아직 측정되지 않음",
        _ => return None,
    })
}
