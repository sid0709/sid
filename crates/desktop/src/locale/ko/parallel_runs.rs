pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Agent runs" => "에이전트 작업",
        "Describe a background task" => "백그라운드에서 할 작업을 입력하세요",
        "Open a website to start a background run." => {
            "웹사이트를 열면 백그라운드 작업을 시작할 수 있습니다."
        }
        "All background run slots are in use." => "동시에 실행할 수 있는 작업 수에 도달했습니다.",
        "Preparing the task" => "작업 준비 중",
        "The run’s page stopped responding." => "작업 중인 페이지가 응답을 멈췄습니다.",
        "The tab left the run’s site." => "탭이 이 작업에 지정된 사이트를 벗어났습니다.",
        "Sid will use a new tab on {} and ask before changing a page." => {
            "Sid가 {}의 새 탭에서 작업하며, 페이지를 변경하기 전에 확인을 요청합니다."
        }
        "{} of {} runs active" => "{}개 실행 중 (최대 {}개)",
        "Start run" => "작업 시작",
        "Run history" => "실행 기록",
        "Waiting for approval" => "승인 대기 중",
        "Allow once" => "이번에만 허용",
        "Open tab" => "탭 열기",
        "Cancelled" => "취소됨",
        "Scheduled · {}" => "예약 작업 · {}",
        "View steps" => "작업 단계 보기",
        "The page changed while Sid was waiting for approval." => {
            "Sid가 승인을 기다리는 동안 페이지가 변경되었습니다."
        }
        "This tab already has an agent task." => "이 탭에서 이미 에이전트 작업이 진행 중입니다.",
        "Stop the agent task before moving this tab." => {
            "이 탭을 이동하려면 에이전트 작업을 먼저 중지하세요."
        }
        _ => return None,
    })
}
