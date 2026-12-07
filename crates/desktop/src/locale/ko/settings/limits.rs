//! Korean for Settings > Performance > Resource limits and its status line, in the words Chrome,
//! Edge and Whale use. The speeds of the presets keep Chrome's names.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Network speed" => "네트워크 속도",
        "Slows the network of every page of this profile, private windows included, to see how a site loads on a poor connection. It never cuts the network off." => {
            "이 프로필의 모든 페이지(시크릿 창 포함)의 네트워크 속도를 낮춰 느린 연결에서 사이트가 어떻게 로드되는지 확인합니다. 네트워크를 완전히 끊지는 않습니다."
        }
        "3G" => "3G",
        "Slow 4G" => "느린 4G",
        "Fast 4G" => "빠른 4G",
        "Custom network" => "사용자 지정 네트워크",
        "Download and upload in kilobits a second, and how long each request waits before it starts, in milliseconds." => {
            "다운로드와 업로드 속도(초당 킬로비트), 그리고 각 요청이 시작되기 전에 기다리는 시간(밀리초)입니다."
        }
        "Download speed in kilobits a second" => "다운로드 속도(초당 킬로비트)",
        "Upload speed in kilobits a second" => "업로드 속도(초당 킬로비트)",
        "Delay of each request in milliseconds" => "각 요청의 지연 시간(밀리초)",
        "Download (kbit/s)" => "다운로드(kbit/s)",
        "Upload (kbit/s)" => "업로드(kbit/s)",
        "Delay (ms)" => "지연 시간(ms)",
        "Processor speed" => "프로세서 속도",
        "Slows the processor of every page of this profile, to see how a site runs on an older phone or computer." => {
            "이 프로필의 모든 페이지에서 프로세서 속도를 낮춰 오래된 휴대전화나 컴퓨터에서 사이트가 어떻게 동작하는지 확인합니다."
        }
        "2× slower" => "2배 느리게",
        "4× slower" => "4배 느리게",
        "6× slower" => "6배 느리게",
        "20× slower" => "20배 느리게",
        "Put inactive tabs to sleep" => "비활성 탭 절전 모드로 전환",
        "Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded. With Discard inactive tabs, the shorter time decides." => {
            "Sid는 이 시간 동안 숨겨져 있던 탭의 페이지를 해제하고, 탭을 열면 다시 로드합니다. 고정된 탭, 미디어를 재생 중인 탭, 항상 활성 상태로 유지할 사이트는 그대로 로드됩니다. 비활성 탭 메모리 해제와 함께 설정하면 더 짧은 시간이 적용됩니다."
        }
        "After 5 minutes" => "5분 후",
        "After 15 minutes" => "15분 후",
        "After 30 minutes" => "30분 후",
        "After 1 hour" => "1시간 후",
        "Script memory limit" => "스크립트 메모리 제한",
        "The most memory the scripts of one page may use. It applies to every profile and window from the next start of Sid." => {
            "페이지 하나의 스크립트가 사용할 수 있는 최대 메모리입니다. Sid를 다시 시작한 후 모든 프로필과 창에 적용됩니다."
        }
        "Default" => "기본값",
        "Change" => "변경",
        "512 MB" => "512MB",
        "1 GB" => "1GB",
        "2 GB" => "2GB",
        "4 GB" => "4GB",
        "A page that needs more memory than the limit stops working and shows a crash page, and a limit that is too small can break sites. It applies to every profile and window, and takes effect when Sid starts again. Leave it on Default unless you are testing." => {
            "제한보다 많은 메모리가 필요한 페이지는 작동을 멈추고 비정상 종료 페이지가 표시되며, 제한이 너무 작으면 사이트가 제대로 동작하지 않을 수 있습니다. 모든 프로필과 창에 적용되며 Sid를 다시 시작하면 적용됩니다. 테스트하는 경우가 아니라면 기본값으로 두세요."
        }
        // The task manager page, sid://tasks.
        "Task manager" => "작업 관리자",
        "See what each tab and part of Sid is using right now, and end a process." => {
            "각 탭과 Sid의 각 부분이 지금 사용 중인 리소스를 확인하고, 프로세스를 종료할 수 있습니다."
        }
        "What each tab and part of Sid is using, updated every second." => {
            "각 탭과 Sid의 각 부분이 사용 중인 리소스를 1초마다 업데이트합니다."
        }
        "The task manager is not shown in a private window" => {
            "시크릿 창에서는 작업 관리자를 표시하지 않습니다"
        }
        "It lists the tabs of every window, which a private window keeps to itself." => {
            "작업 관리자는 모든 창의 탭을 나열하는데, 시크릿 창은 자신의 탭을 다른 창에 공개하지 않습니다."
        }
        "Memory in use" => "사용 중인 메모리",
        "Everything Sid has running: its tabs, extensions and helper processes together." => {
            "Sid가 실행 중인 모든 것(탭, 확장 프로그램, 보조 프로세스)의 합계입니다."
        }
        "Waiting for the list" => "목록을 기다리는 중",
        "Chromium has not reported its tasks yet." => {
            "Chromium이 아직 작업 목록을 보고하지 않았습니다."
        }
        "Memory {} · CPU {}%" => "메모리 {} · CPU {}%",
        "End process" => "프로세스 종료",
        // The status line.
        "The script memory limit changes when Sid starts again." => {
            "스크립트 메모리 제한은 Sid를 다시 시작하면 변경됩니다."
        }
        _ => return None,
    })
}
