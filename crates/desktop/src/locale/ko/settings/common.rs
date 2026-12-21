//! Korean for the words that several Settings pages share: the bookmark, download and
//! history pages, the system pages, the notes of guest and private windows, connected apps,
//! the command line, Secure DNS, the blocker, performance and updates.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Bookmarks: the folders, and what can be done to a folder or a bookmark.
        "New Folder" => "새 폴더",
        "At the top of the bookmarks." => "북마크 최상위에 만듭니다.",
        "New folder" => "새 폴더",
        "Folders" => "폴더",
        "No bookmarks yet" => "아직 북마크가 없습니다",
        "Pages saved in this profile." => "이 프로필에 저장된 페이지입니다.",
        // Downloads.
        "No downloads yet" => "아직 다운로드한 파일이 없습니다",
        "Download settings" => "다운로드 설정",
        "Downloads this session" => "이번 세션의 다운로드",
        // System information: the profile, the engine, the graphics, the open tabs, the preferences.
        "Profile" => "프로필",
        "Profile files" => "프로필 파일",
        "Windowless rendering" => "창 없는 렌더링",
        "Off. Start Sid with SID_REMOTE_DEBUGGING_PORT to turn it on." => {
            "꺼짐. 켜려면 SID_REMOTE_DEBUGGING_PORT를 설정한 상태로 Sid를 시작하세요."
        }
        "Remote debugging" => "원격 디버깅",
        "This build of Sid and its active profile." => "이 Sid 빌드와 활성 프로필입니다.",
        "Components" => "구성요소",
        "Versions of the browser components." => "브라우저 구성요소의 버전입니다.",
        "Chromium’s process isolation." => "Chromium의 프로세스 격리입니다.",
        "Profile information" => "프로필 정보",
        "The active profile and its data folder." => "활성 프로필과 데이터 폴더입니다.",
        "WebGL 2" => "WebGL 2",
        "WebGL" => "WebGL",
        "WebGPU" => "WebGPU",
        "Rendering APIs available to Sid." => "Sid에서 사용할 수 있는 렌더링 API입니다.",
        "No tabs are open" => "열려 있는 탭이 없습니다",
        "Open tabs" => "열린 탭",
        "Tabs in this window." => "이 창의 탭입니다.",
        "Search engine" => "검색엔진",
        "Restore session" => "세션 복원",
        "Site exceptions" => "사이트 예외",
        "Browser preferences" => "브라우저 환경설정",
        "Preferences for this profile." => "이 프로필의 환경설정입니다.",
        "Dino" => "공룡 게임",
        "Press Space or click the game to jump." => {
            "점프하려면 Space 키를 누르거나 게임을 클릭하세요."
        }
        // Policy, the blocked-site page, the agent runs and the other system pages.
        "No policies are set" => "설정된 정책이 없습니다",
        "Where Sid reads its policy" => "Sid가 정책을 읽는 위치",
        "Policy" => "정책",
        "Enterprise policies applied to this browser." => "이 브라우저에 적용된 기업 정책입니다.",
        "Your organization blocked this site" => "조직에서 이 사이트를 차단했습니다",
        "The policies your organization set for Sid." => "조직에서 Sid에 설정한 정책입니다.",
        "Site blocked" => "사이트 차단됨",
        "Runs are kept in regular windows." => "실행 기록은 일반 창에 보관됩니다.",
        "Agent runs" => "에이전트 실행 기록",
        "Each run's task, its steps and the screens the agent saw." => {
            "각 실행의 작업, 단계, 에이전트가 본 화면입니다."
        }
        "Sid has no page for this Chromium address: it shows internals Sid does not expose." => {
            "이 Chromium 주소는 Sid가 제공하지 않는 내부 정보를 보여 주므로, Sid에는 이 주소의 페이지가 없습니다."
        }
        "DNS, sockets, and proxy tools." => "DNS, 소켓, 프록시 도구입니다.",
        "This build of Sid, its engine and its profile." => "이 Sid 빌드와 엔진, 프로필입니다.",
        "Network internals" => "네트워크 내부 정보",
        "Crash reports stored on this computer." => "이 컴퓨터에 저장된 비정상 종료 보고서입니다.",
        "Crashes" => "비정상 종료",
        // Open-source notices.
        "This browser. All rights reserved; the notice is in the LICENSE file that ships with Sid." => {
            "이 브라우저입니다. 모든 권리는 보유자에게 있으며, 고지문은 Sid와 함께 제공되는 LICENSE 파일에 있습니다."
        }
        "The browser engine. BSD-3-Clause, with the licenses of its own components in CREDITS.html." => {
            "브라우저 엔진입니다. BSD-3-Clause 라이선스이며, 자체 구성요소의 라이선스는 CREDITS.html에 있습니다."
        }
        "Hosts Chromium inside Sid. BSD-3-Clause, in LICENSE.txt." => {
            "Sid 안에서 Chromium을 실행합니다. BSD-3-Clause 라이선스이며, LICENSE.txt에 있습니다."
        }
        "Draws Sid’s native interface. Apache-2.0." => {
            "Sid의 네이티브 인터페이스를 그립니다. Apache-2.0 라이선스입니다."
        }
        "GPUI" => "GPUI",
        "Each under its own license, as Cargo.lock lists them." => {
            "각각 자체 라이선스를 따르며, Cargo.lock에 나열되어 있습니다."
        }
        "Rust crates" => "Rust 크레이트",
        "Show" => "표시",
        "The notices that ship with Sid, in its folder." => {
            "Sid와 함께 제공되는 고지문으로, Sid 폴더에 있습니다."
        }
        "License files" => "라이선스 파일",
        "Open-source notices" => "오픈소스 라이선스 고지",
        // One site's page: zoom, data and choices.
        "Site zoom" => "사이트 확대/축소",
        "Clear this site's cookies and storage?" => "이 사이트의 쿠키와 저장소를 삭제할까요?",
        "Remove cookies and storage for this origin." => "이 출처의 쿠키와 저장소를 삭제합니다.",
        "Clear site data" => "사이트 데이터 삭제",
        "Reset choices" => "설정 초기화",
        "Remove the custom choices for this site?" => "이 사이트의 맞춤 설정을 삭제할까요?",
        "Reset site choices" => "사이트 설정 초기화",
        "Page unavailable" => "페이지를 사용할 수 없음",
        // Guest and private windows: what they have no page for.
        "This window’s browsing data is temporary." => {
            "이 창의 인터넷 사용 기록은 임시로만 보관됩니다."
        }
        "The Memory Vault belongs to regular profiles." => {
            "메모리 보관함은 일반 프로필에서 사용할 수 있습니다."
        }
        "Saved entries are available in a regular profile." => {
            "저장된 항목은 일반 프로필에서 사용할 수 있습니다."
        }
        "Private browsing session" => "시크릿 세션",
        "Connections belong to a regular browser profile." => {
            "연결은 일반 브라우저 프로필에서 사용할 수 있습니다."
        }
        "Connected accounts" => "연결된 계정",
        "Guest session" => "게스트 세션",
        "Guest tabs are discarded when the window closes." => "게스트 탭은 창을 닫으면 삭제됩니다.",
        "Open the start page" => "시작 페이지 열기",
        "Chromium blocks third-party cookies in private windows." => {
            "Chromium은 시크릿 창에서 서드 파티 쿠키를 차단합니다."
        }
        "Before a page on a public list of phishing and malware sites opens, Sid warns you. Private and guest windows always do." => {
            "피싱 및 멀웨어 사이트의 공개 목록에 있는 페이지가 열리기 전에 Sid가 경고합니다. 시크릿 창과 게스트 창에서는 항상 경고합니다."
        }
        "Browser-wide permission defaults use Chromium’s guest settings." => {
            "브라우저 전체의 권한 기본값은 Chromium의 게스트 설정을 따릅니다."
        }
        "Guest permissions" => "게스트 권한",
        "Extensions are available in regular profiles" => {
            "확장 프로그램은 일반 프로필에서 사용할 수 있습니다"
        }
        // Saved sign-ins.
        "{} password to change" => "비밀번호 {}개 변경 필요",
        "Weak or reused, judged on this computer, or found in a breach when you check." => {
            "이 컴퓨터에서 약하거나 재사용된 것으로 판단되었거나, 확인할 때 유출된 것으로 발견된 비밀번호입니다."
        }
        "Copy Code" => "인증 코드 복사",
        "Copy Password" => "비밀번호 복사",
        "Edit" => "수정",
        // Connected accounts and MCP servers.
        "Recent email" => "최근 이메일",
        "Upcoming events" => "예정된 일정",
        "Revoke access" => "액세스 권한 취소",
        "Disconnect" => "연결 해제",
        "Disable" => "사용 중지",
        "Refresh tools" => "도구 새로고침",
        "Remove server" => "서버 삭제",
        "Tool" => "도구",
        "JSON arguments" => "JSON 인수",
        "Run a tool" => "도구 실행",
        "{} · {} tools" => "{} · 도구 {}개",
        // Command line: other programs using Sid.
        "Let other programs use Sid" => "다른 프로그램이 Sid를 사용하도록 허용",
        "The sid command and AI apps through MCP can then see the tabs of Sid's regular windows and open, read and use their pages, as you could. Sid asks you before each new program; private windows stay out of reach. While this is off, every command is refused (exit code 6), and so is every other program." => {
            "이 설정을 켜면 sid 명령과 MCP를 통한 AI 앱이 Sid 일반 창의 탭을 볼 수 있고, 사용자처럼 해당 페이지를 열고 읽고 사용할 수 있습니다. 새 프로그램마다 사용하기 전에 Sid가 사용자에게 먼저 묻고, 시크릿 창에는 접근할 수 없습니다. 이 설정이 꺼져 있는 동안에는 모든 명령이 거부되고(종료 코드 6), 다른 모든 프로그램도 거부됩니다."
        }
        "Sid could not listen for programs" => "Sid가 프로그램의 연결을 받을 수 없습니다",
        "Debug mode: let these programs run the agent" => {
            "디버그 모드: 이 프로그램들이 에이전트를 실행하도록 허용"
        }
        "A program you allowed may then start the agent in the panel of Sid's front window with a request of its own, as if you typed it, read how the run stands, answer its questions, stop it and save its logs (sid agent). It is for finding out why a task fails; the chat says when a run came this way. Leave it off otherwise." => {
            "허용한 프로그램이 Sid 맨 앞 창의 패널에서 직접 입력하신 것처럼 자기 요청으로 에이전트를 시작하고, 진행 상황을 읽고, 질문에 답하고, 멈추고, 로그를 저장할 수 있습니다(sid agent). 작업이 왜 실패하는지 찾기 위한 기능이며, 이렇게 시작된 실행은 대화에 표시됩니다. 그 밖에는 꺼 두세요."
        }
        "Using Sid now: {}" => "현재 Sid 사용 중: {}",
        "Stop ends their connections; a program allowed until Sid quits is asked again." => {
            "‘중지’를 누르면 연결이 끊어지며, Sid를 종료할 때까지 허용한 프로그램은 다시 허용 여부를 묻습니다."
        }
        "{} may always use Sid" => "{}의 Sid 사용 항상 허용",
        "{} · since {}" => "{} · {}부터",
        "Add it to the app's MCP servers; Sid asks you the first time the app uses it." => {
            "앱의 MCP 서버에 추가하면, 앱이 Sid를 처음 사용할 때 Sid가 사용자에게 묻습니다."
        }
        "The MCP entry for an assistant or an editor" => "어시스턴트나 편집기용 MCP 항목",
        "Open a page and list its controls" => "페이지를 열고 컨트롤 목록 보기",
        "Use a control" => "컨트롤 사용",
        "Other programs using Sid" => "Sid를 사용하는 다른 프로그램",
        // Home page, default browser.
        "Home page address" => "홈페이지 주소",
        "Enter custom web address" => "맞춤 웹 주소 입력",
        "Use Start Page" => "시작 페이지 사용",
        "Use the Start Page or enter a custom web address." => {
            "시작 페이지를 사용하거나 맞춤 웹 주소를 입력하세요."
        }
        "Home page" => "홈페이지",
        "Sid isn’t your default browser" => "Sid가 기본 브라우저가 아닙니다",
        // Secure DNS.
        "Automatic" => "자동",
        "Cloudflare" => "Cloudflare",
        "Quad9" => "Quad9",
        "Secure DNS provider" => "보안 DNS 제공업체",
        "Make it harder for people with access to your internet traffic to see which sites you visit. Sid uses a secure connection to look up a site’s IP address in the DNS (Domain Name System). For every profile, except a profile that uses a proxy, whose sites its proxy looks up." => {
            "인터넷 트래픽에 접근할 수 있는 사람이 사용자가 방문하는 사이트를 알아내기 어렵게 합니다. Sid는 보안 연결을 사용해 DNS(도메인 이름 시스템)에서 사이트의 IP 주소를 조회합니다. 프록시를 사용하는 프로필을 제외한 모든 프로필에 적용되며, 프록시를 사용하는 프로필의 사이트는 해당 프록시가 조회합니다."
        }
        "Secure DNS" => "보안 DNS",
        // Shields: a site it does not block, and the blocker's report.
        "Block Again" => "다시 차단",
        "Ads and trackers are not blocked on this site." => {
            "이 사이트에서는 광고와 추적기가 차단되지 않습니다."
        }
        "{} of {} requests ({}%)" => "요청 {1}개 중 {0}개({2}%)",
        "Today" => "오늘",
        "Last 30 days" => "지난 30일",
        "{}: {} stopped" => "{}: {}개 차단됨",
        "Requests stopped on each of the last 14 days" => "지난 14일 동안 날짜별로 차단된 요청",
        "Stopped most in the last 30 days" => "지난 30일 동안 가장 많이 차단됨",
        "Clear Report" => "보고서 삭제",
        "Clear the blocker’s report?" => "차단 기능 보고서를 삭제할까요?",
        "Forget the days counted so far." => "지금까지 집계한 날짜별 기록을 삭제합니다.",
        "Clear report" => "보고서 삭제",
        // Site Settings and Performance.
        "Search sites" => "사이트 검색",
        "Sites in this profile’s browsing history or with their own settings." => {
            "이 프로필의 방문 기록에 있거나 개별 설정이 있는 사이트입니다."
        }
        "Edit a site to keep active" => "활성 상태로 유지할 사이트 수정",
        "Moderate" => "보통",
        "Balanced" => "균형",
        "Maximum" => "최대",
        "Memory Saver level" => "메모리 절약 모드 수준",
        "Energy Saver" => "에너지 절약 모드",
        "Reduce background activity and visual effects to save power." => {
            "전력을 절약하도록 백그라운드 활동과 시각 효과를 줄입니다."
        }
        "20% or lower" => "20% 이하",
        "Unplugged" => "전원 연결 해제",
        "Turn on Energy Saver" => "에너지 절약 모드 켜기",
        // About: updates.
        "Sid {} is available" => "Sid {} 사용 가능",
        "A check found a release newer than this one. Choose Check to install it, or open the releases page." => {
            "업데이트 확인에서 현재 버전보다 새로운 릴리스를 찾았습니다. 설치하려면 ‘확인’을 선택하거나 릴리스 페이지를 여세요."
        }
        "{} Last checked {}." => "{} 마지막 확인: {}.",
        "Sid {} was kept beside this copy when it was last updated. Going back restarts Sid and removes this version; your settings and data stay." => {
            "마지막으로 업데이트할 때 Sid {} 버전이 이 설치본 옆에 보관되었습니다. 이전 버전으로 돌아가면 Sid가 다시 시작되고 이 버전이 삭제되지만, 설정과 데이터는 그대로 유지됩니다."
        }
        "Go back" => "돌아가기",
        "Go back to the previous version" => "이전 버전으로 돌아가기",
        // History.
        "Clear history" => "방문 기록 삭제",
        "Remove the browsing history for this profile?" => "이 프로필의 방문 기록을 삭제할까요?",
        "Clear browsing history" => "방문 기록 삭제",
        "Question" => "질문",
        "The article about … I read last week" => "지난주에 읽은 … 관련 기사",
        "Describe a page you saw before. Sid looks at the titles, addresses and days of your history, never at the pages themselves." => {
            "이전에 본 페이지를 설명해 주세요. Sid는 방문 기록의 제목, 주소, 날짜만 보고 페이지 자체는 절대 보지 않습니다."
        }
        "Ask Sid about your history" => "방문 기록에 대해 Sid에게 묻기",
        "Search history" => "방문 기록 검색",
        "Earlier" => "이전",
        "No matching pages." => "일치하는 페이지가 없습니다.",
        "Back to History" => "방문 기록으로 돌아가기",
        // Bookmarks: export, edit and move.
        "An HTML file other browsers import." => {
            "다른 브라우저에서 가져올 수 있는 HTML 파일입니다."
        }
        "Export bookmarks" => "북마크 내보내기",
        "New Folder Inside" => "새 하위 폴더",
        "Rename" => "이름 변경",
        "Delete this folder, the folders inside it and their bookmarks?" => {
            "이 폴더와 하위 폴더, 그 안의 북마크를 삭제할까요?"
        }
        "{} bookmark" => "북마크 {}개",
        "Bookmark" => "북마크",
        "A new name and address for a bookmark in any folder." => {
            "어느 폴더에 있든 북마크의 새 이름과 주소를 지정합니다."
        }
        "Edit a bookmark" => "북마크 수정",
        "The top of the bookmarks" => "북마크 최상위",
        "Folder" => "폴더",
        "Move" => "이동",
        "Into another folder, or to the top." => "다른 폴더 또는 최상위로 이동합니다.",
        "Move a bookmark" => "북마크 이동",
        "Search bookmarks" => "북마크 검색",
        "Search open tabs" => "열린 탭 검색",
        // Signing in to Google, and the default browser.
        "Cancel sign-in" => "로그인 취소",
        "Finish signing in in the browser window that opened." => {
            "열린 브라우저 창에서 로그인을 완료하세요."
        }
        "Waiting for Google" => "Google 응답 대기 중",
        "Sid is your default browser" => "Sid가 기본 브라우저입니다",
        _ => return None,
    })
}
