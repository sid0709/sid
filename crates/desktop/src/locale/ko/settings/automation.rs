//! Korean for the agent's automation pages and messages: scheduled tasks, recorded routines and
//! the notifications and run notes that come of them, in the words Chrome, Edge and Whale use.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    scheduled(english)
        .or_else(|| routines(english))
        .or_else(|| gestures(english))
        .or_else(|| tor(english))
}

fn tor(english: &str) -> Option<&'static str> {
    Some(match english {
        // The entry in the list of Settings pages, and the menu.
        "Tor Window" => "Tor 창",
        "A private window whose traffic goes through Tor. It is not Tor Browser." => {
            "트래픽이 Tor를 거치는 비공개 창입니다. Tor 브라우저는 아닙니다."
        }
        "New Tor Window" => "새 Tor 창",
        // The page.
        "Tor window" => "Tor 창",
        "A Tor window is a private window whose traffic goes through Tor, so the sites you visit see Tor's address and not yours. It is not Tor Browser. It does not hide what your browser tells every site about itself (its version, screen, fonts, language and settings), so a site can tell that it is Sid and may recognize it again. Do not use it to sign in to accounts that know who you are." => {
            "Tor 창은 트래픽이 Tor를 거치는 비공개 창이어서, 방문한 사이트에는 내 주소가 아닌 Tor의 주소가 보입니다. Tor 브라우저가 아닙니다. 브라우저가 모든 사이트에 알려 주는 정보(버전, 화면, 글꼴, 언어, 설정)는 숨기지 않으므로 사이트가 Sid임을 알아볼 수 있고 다시 알아볼 수도 있습니다. 내가 누구인지 아는 계정에 로그인하는 데는 사용하지 마세요."
        }
        "Tor windows open from a regular window" => "Tor 창은 일반 창에서 열 수 있습니다",
        "Open Settings in a regular window to open one." => {
            "Tor 창을 열려면 일반 창에서 설정을 여세요."
        }
        "New Tor window" => "새 Tor 창",
        "A private window whose traffic goes through Tor. It opens when Tor is ready to carry it." => {
            "트래픽이 Tor를 거치는 비공개 창입니다. Tor가 준비되면 열립니다."
        }
        "Open" => "열기",
        "Tor" => "Tor",
        "Starting Tor…" => "Tor를 시작하는 중…",
        "Connecting to Tor… {}% {}" => "Tor에 연결하는 중… {}% {}",
        "Connecting to Tor… {}%" => "Tor에 연결하는 중… {}%",
        "Connected. Tor window traffic goes through Tor." => {
            "연결되었습니다. Tor 창의 트래픽은 Tor를 거칩니다."
        }
        "Connected to Tor." => "Tor에 연결되었습니다.",
        "Tor stopped." => "Tor가 중지되었습니다.",
        "Tor could not start" => "Tor를 시작하지 못했습니다",
        "Try again" => "다시 시도",
        "Details" => "자세히",
        "Installing Tor" => "Tor 설치 중",
        "Tor was not installed" => "Tor를 설치하지 못했습니다",
        "Tor was installed" => "Tor를 설치했습니다",
        "Version {}" => "버전 {}",
        "Tor on this computer" => "이 컴퓨터의 Tor",
        "Tor {} at {}" => "Tor {} ({})",
        "Sid found no Tor. It can download the official Tor Expert Bundle (about 20 MB) and check that the Tor Project signed it." => {
            "Sid가 Tor를 찾지 못했습니다. 공식 Tor Expert Bundle(약 20MB)을 내려받아 Tor 프로젝트가 서명한 것인지 확인할 수 있습니다."
        }
        "Download Tor" => "Tor 다운로드",
        "Download the Tor Expert Bundle? This computer connects to dist.torproject.org and keys.openpgp.org directly for it, not through Tor and not through a proxy. Sid checks that the list of hashes is signed by the Tor Browser Developers key before it installs anything, and installs it in its own folder." => {
            "Tor Expert Bundle을 내려받을까요? 이를 위해 이 컴퓨터가 dist.torproject.org와 keys.openpgp.org에 Tor나 프록시를 거치지 않고 직접 연결합니다. Sid는 해시 목록이 Tor Browser Developers 키로 서명되었는지 확인한 뒤에만 설치하며, Sid 전용 폴더에 설치합니다."
        }
        "Sid found no Tor, and the Tor Project makes no bundle for this computer. Install Tor yourself and open this page again." => {
            "Sid가 Tor를 찾지 못했고 Tor 프로젝트는 이 컴퓨터용 번들을 만들지 않습니다. Tor를 직접 설치한 뒤 이 페이지를 다시 여세요."
        }
        "What a Tor window does" => "Tor 창의 동작",
        "Goes through Tor" => "Tor를 거칩니다",
        "All of the window's page traffic goes out through Tor. Tor looks up the names of sites, not this computer. While Tor is not ready the window has no way out at all." => {
            "창의 모든 페이지 트래픽이 Tor를 거쳐 나갑니다. 사이트 이름은 이 컴퓨터가 아니라 Tor가 조회합니다. Tor가 준비되기 전에는 창이 나갈 길이 전혀 없습니다."
        }
        "Cannot leak around Tor" => "Tor를 우회해 새지 않습니다",
        "WebRTC is limited to what goes through Tor, QUIC and other UDP are not used, and the window looks nothing up ahead of time." => {
            "WebRTC는 Tor를 거치는 것으로 제한되고, QUIC 등 UDP는 사용하지 않으며, 창은 미리 조회하는 일이 없습니다."
        }
        "Keeps nothing" => "아무것도 남기지 않습니다",
        "No history, saved passwords, cards or addresses, no extensions and no third-party cookies. Cookies and site data go when the last Tor window closes." => {
            "방문 기록, 저장된 비밀번호·카드·주소, 확장 프로그램, 서드 파티 쿠키가 없습니다. 쿠키와 사이트 데이터는 마지막 Tor 창이 닫힐 때 삭제됩니다."
        }
        "Opens onion addresses" => "onion 주소를 엽니다",
        "Addresses that end in .onion open, since Tor handles them." => {
            ".onion으로 끝나는 주소는 Tor가 처리하므로 열 수 있습니다."
        }
        "Does not hide that it is Sid" => "Sid임을 숨기지 않습니다",
        "Sites can see which browser it is, the size of the screen, the fonts and the language. People who use Tor Browser look alike to sites; people who use this window do not." => {
            "사이트는 어떤 브라우저인지, 화면 크기, 글꼴, 언어를 볼 수 있습니다. Tor 브라우저를 쓰는 사람들은 사이트에 서로 비슷하게 보이지만, 이 창을 쓰는 사람들은 그렇지 않습니다."
        }
        "Where Tor comes from" => "Tor의 출처",
        "Tor is the program on this computer, or the official Tor Expert Bundle that Sid downloaded after you agreed. Nothing is installed that was not signed by the Tor Project." => {
            "Tor는 이 컴퓨터에 있는 프로그램이거나, 동의한 뒤 Sid가 내려받은 공식 Tor Expert Bundle입니다. Tor 프로젝트가 서명하지 않은 것은 설치되지 않습니다."
        }
        "Download from" => "다운로드 위치",
        "Signed by" => "서명한 주체",
        "Tor Browser Developers, {}" => "Tor Browser Developers, {}",
        // The bar of the window.
        "This is not Tor Browser: it does not hide that it is Sid or what your browser reveals about itself." => {
            "Tor 브라우저가 아닙니다. Sid임을, 또는 브라우저가 스스로 드러내는 정보를 숨기지 않습니다."
        }
        // Messages.
        "Sid has no copy of Tor to start." => "Sid가 시작할 Tor가 없습니다.",
        // The bar and the start page of a Tor window, and the check through Tor.
        "Connected through Tor" => "Tor를 통해 연결됨",
        "Asking check.torproject.org whether pages go out through Tor…" => {
            "페이지가 Tor를 거쳐 나가는지 check.torproject.org에 확인하는 중…"
        }
        "Verified by check.torproject.org: pages go out through Tor." => {
            "check.torproject.org에서 확인됨: 페이지가 Tor를 거쳐 나갑니다."
        }
        "Verified by check.torproject.org: sites see the Tor address {}, not yours." => {
            "check.torproject.org에서 확인됨: 사이트에는 내 주소가 아니라 Tor 주소 {}가 보입니다."
        }
        "check.torproject.org says this request did not come through Tor. Do not use this window." => {
            "check.torproject.org에 따르면 이 요청은 Tor를 거치지 않았습니다. 이 창을 쓰지 마세요."
        }
        "The check could not be done: {}" => "확인하지 못했습니다: {}",
        "Step {} of 4: {}" => "4단계 중 {}단계: {}",
        "Nothing this window loads leaves your computer until Tor is connected." => {
            "Tor가 연결되기 전까지 이 창에서 여는 것은 아무것도 이 컴퓨터 밖으로 나가지 않습니다."
        }
        "Test in a page" => "페이지로 확인",
        "Reach the Tor network" => "Tor 네트워크에 닿기",
        "Get the list of relays" => "중계 서버 목록 받기",
        "Learn about the relays" => "중계 서버 정보 읽기",
        "Build a private path" => "비공개 경로 만들기",
        "Sid's Tor is reaching a first relay of the Tor network." => {
            "Sid의 Tor가 Tor 네트워크의 첫 중계 서버에 연결하고 있습니다."
        }
        "Tor is downloading the signed list of the network's relays." => {
            "Tor가 네트워크 중계 서버들의 서명된 목록을 내려받고 있습니다."
        }
        "Tor is reading what each relay offers, so that it can choose among them." => {
            "Tor가 경로에 쓸 중계 서버를 고르려고 각 서버의 정보를 읽고 있습니다."
        }
        "Tor is building an encrypted path through three relays. Sites will see the last relay's address, not yours." => {
            "Tor가 중계 서버 세 곳을 거치는 암호화된 경로를 만들고 있습니다. 사이트에는 내 주소가 아니라 마지막 중계 서버의 주소가 보입니다."
        }
        "Each page this window opens goes through three Tor relays, and sites see the last one's address, not yours." => {
            "이 창에서 여는 모든 페이지는 Tor 중계 서버 세 곳을 거치고, 사이트에는 내 주소가 아니라 마지막 서버의 주소가 보입니다."
        }
        "Pages in this window go out through the Tor network." => {
            "이 창의 페이지는 Tor 네트워크를 거쳐 나갑니다."
        }
        "How Tor works here" => "여기서 Tor가 하는 일",
        // Settings > Tor Window: how to tell that Tor works.
        "How to tell that Tor works" => "Tor가 제대로 동작하는지 확인하는 법",
        "Connecting" => "연결",
        "Checked by Sid" => "Sid의 자동 확인",
        "See it yourself" => "직접 확인하기",
        "Tor first reaches a relay, downloads the signed list of the network's relays, reads what they offer, and builds an encrypted path through three of them. The bar of a Tor window fills as it goes, and nothing the window loads leaves this computer before it is done." => {
            "Tor는 먼저 중계 서버 하나에 닿고, 네트워크 중계 서버들의 서명된 목록을 받고, 각 서버의 정보를 읽은 뒤, 그중 세 곳을 거치는 암호화된 경로를 만듭니다. 그동안 Tor 창의 막대가 차오르며, 끝나기 전에는 창에서 여는 것이 이 컴퓨터 밖으로 나가지 않습니다."
        }
        "As soon as Tor is connected, Sid asks the Tor Project's check.torproject.org, through Tor, whether the request came from the Tor network. The answer, with the address sites see, shows in the bar and on the Tor window's start page." => {
            "Tor가 연결되면 Sid가 곧바로 Tor를 거쳐 Tor 프로젝트의 check.torproject.org에 요청이 Tor 네트워크에서 왔는지 묻습니다. 그 답과 사이트에 보이는 주소가 Tor 창의 막대와 시작 페이지에 나옵니다."
        }
        "In a Tor window, press Test in a page: check.torproject.org should say that the browser is configured to use Tor. The same page in a regular window says that you are not using Tor, and shows your own address." => {
            "Tor 창에서 페이지로 확인을 누르세요. check.torproject.org가 이 브라우저가 Tor를 쓰도록 설정되어 있다고 말해야 합니다. 같은 페이지를 일반 창에서 열면 Tor를 쓰고 있지 않다고 하고 내 실제 주소를 보여 줍니다."
        }
        "Connecting to Tor… {}% · Step {} of 4: {}" => {
            "Tor에 연결 중… {}% · 4단계 중 {}단계: {}"
        }
        "Checked through Tor" => "Tor 경유 확인",
        "Built into Sid: Tor {}" => "Sid에 내장됨: Tor {}",
        "Sid's copy of Tor does not run on this computer." => {
            "Sid에 설치된 Tor가 이 컴퓨터에서 실행되지 않습니다."
        }
        "Tor was installed but does not run on this computer." => {
            "Tor를 설치했지만 이 컴퓨터에서 실행되지 않습니다."
        }
        "Tor could not be started: {}" => "Tor를 시작할 수 없습니다: {}",
        "The Tor Project makes no bundle for this computer." => {
            "Tor 프로젝트는 이 컴퓨터용 번들을 만들지 않습니다."
        }
        "Looking for the newest release" => "최신 릴리스를 찾는 중",
        "Downloading Tor" => "Tor를 내려받는 중",
        "Checking the signature" => "서명을 확인하는 중",
        "Installing" => "설치하는 중",
        "{} could not be fetched: {}" => "{}을(를) 가져오지 못했습니다: {}",
        "{} could not be read: {}" => "{}을(를) 읽지 못했습니다: {}",
        "No stable release of Tor was found." => "Tor의 안정 버전을 찾지 못했습니다.",
        "The download did not pass the check, so it was not installed. ({})" => {
            "내려받은 파일이 확인을 통과하지 못해 설치하지 않았습니다. ({})"
        }
        "The download could not be installed: {}" => "내려받은 파일을 설치하지 못했습니다: {}",
        _ => return None,
    })
}

fn gestures(english: &str) -> Option<&'static str> {
    Some(match english {
        // The entry in the list of Settings pages.
        "Mouse Gestures" => "마우스 제스처",
        "Hold the right mouse button and drag to go back, forward, or open and close tabs." => {
            "마우스 오른쪽 버튼을 누른 채 드래그해 뒤로·앞으로 가거나 탭을 열고 닫습니다."
        }
        // The page.
        "Mouse gestures" => "마우스 제스처",
        "Hold the right mouse button and drag the mouse to go back, forward, or open and close a tab. A plain right click still opens the page menu. The page shows the path of the mouse while you drag." => {
            "마우스 오른쪽 버튼을 누른 채 드래그해 뒤로·앞으로 가거나 탭을 열고 닫습니다. 그냥 오른쪽 버튼을 클릭하면 이전처럼 페이지 메뉴가 열립니다. 드래그하는 동안 페이지에 마우스가 지나간 경로가 표시됩니다."
        }
        "Drag distance" => "드래그 거리",
        "How far the mouse must move before it counts as a gesture. A shorter drag is a plain right click." => {
            "마우스를 얼마나 움직여야 제스처로 인정할지 정합니다. 이보다 짧게 움직이면 그냥 오른쪽 클릭으로 처리됩니다."
        }
        "Short" => "짧게",
        "Normal" => "보통",
        "Long" => "길게",
        "Longer" => "더 길게",
        "One stroke" => "한 번 드래그",
        "Two strokes" => "두 번 연속 드래그",
        "What each gesture does" => "제스처별 동작",
        "Drag the way the arrows point. Two arrows are two strokes in a row, such as down and then right." => {
            "화살표 방향으로 드래그하세요. 화살표가 두 개이면 아래로 갔다가 오른쪽으로 가는 것처럼 두 방향으로 연달아 드래그합니다."
        }
        "Reset gestures" => "제스처 초기화",
        "Go back to the four strokes Sid starts with: back, forward, new tab and close tab." => {
            "Sid의 기본 제스처 네 가지(뒤로, 앞으로, 새 탭, 탭 닫기)로 되돌립니다."
        }
        "Reset" => "초기화",
        "What the gesture does" => "제스처 동작",
        // What a gesture can do.
        "Nothing" => "없음",
        "Back" => "뒤로",
        "Forward" => "앞으로",
        "New tab" => "새 탭",
        "Close tab" => "탭 닫기",
        "Reload" => "새로고침",
        "Reopen closed tab" => "닫은 탭 다시 열기",
        "Previous tab" => "이전 탭",
        "Next tab" => "다음 탭",
        "Scroll to top" => "맨 위로 스크롤",
        "Scroll to bottom" => "맨 아래로 스크롤",
        _ => return None,
    })
}

fn scheduled(english: &str) -> Option<&'static str> {
    Some(match english {
        // The group in Settings > Agent.
        "Scheduled tasks" => "예약된 작업",
        "Run a prompt by itself at a set time while Sid is open. A task reads pages and follows links on its own, on the sites you name. Anything that clicks a button, types or sends waits for your approval here. Tasks never run in private windows, and one that could not start within 10 minutes of its time is reported as missed and skipped." => {
            "Sid가 열려 있는 동안 정해진 시간에 프롬프트를 자동으로 실행합니다. 작업은 지정한 사이트에서 페이지를 읽고 링크를 따라가는 일은 스스로 하지만, 버튼 클릭, 입력, 전송은 여기에서 승인할 때까지 기다립니다. 시크릿 창에서는 실행되지 않으며, 예정된 시간에서 10분 안에 시작하지 못한 작업은 놓친 것으로 알리고 건너뜁니다."
        }
        "Add a scheduled task" => "예약 작업 추가",
        // Reminders: scheduled items Sid tells the person, which run nothing.
        "Add a reminder" => "리마인더 추가",
        "Sid tells you at its time, in a notification and on Full Agent's Today. A reminder runs nothing." => {
            "정해진 시간에 Sid가 알림과 Full Agent의 Today로 알려 줍니다. 리마인더는 아무것도 실행하지 않습니다."
        }
        "New reminder" => "새 리마인더",
        "Edit reminder" => "리마인더 수정",
        "Reminder" => "리마인더",
        "What should Sid remind you of?" => "Sid가 알려 줄 내용",
        "Renew the passport" => "여권 갱신하기",
        "Choose what the agent should do, when, and the sites it may use." => {
            "에이전트가 할 일, 실행 시간, 사용할 수 있는 사이트를 정합니다."
        }
        "Add" => "추가",
        "New scheduled task" => "새 예약 작업",
        "Edit scheduled task" => "예약 작업 수정",
        "Waiting for your approval" => "승인 대기 중",
        "These tasks are paused until you decide. Allow runs that one action; Skip refuses it and the task goes on." => {
            "아래 작업은 승인할 때까지 일시중지되어 있습니다. 허용하면 해당 동작 하나만 실행되고, 건너뛰기를 누르면 그 동작은 거부된 채 작업이 계속됩니다."
        }
        "Allow once" => "한 번 허용",
        "Skip" => "건너뛰기",
        "Stop the task" => "작업 중지",
        "Recent scheduled runs" => "최근 예약 실행",
        "Run now" => "지금 실행",
        "Pause" => "일시중지",
        "Resume" => "다시 시작",
        "Edit" => "수정",
        "Delete" => "삭제",
        "Paused" => "일시중지됨",
        "Done" => "완료됨",
        "Not scheduled" => "예약 없음",
        "Next: {}" => "다음 실행: {}",
        "Running" => "실행 중",
        "Completed" => "완료",
        "Failed" => "실패",
        "Stopped" => "중지됨",
        "Missed" => "놓침",
        "Missed {} times" => "{}번 놓침",
        "Once on {} at {}" => "{} {}에 한 번 실행",
        "Every day at {}" => "매일 {}",
        "Weekdays at {}" => "평일 {}",
        "{} at {}" => "{} {}",
        "Mon" => "월",
        "Tue" => "화",
        "Wed" => "수",
        "Thu" => "목",
        "Fri" => "금",
        "Sat" => "토",
        "Sun" => "일",
        // The form.
        "Name" => "이름",
        "Morning weather" => "아침 날씨",
        "What should the agent do?" => "에이전트가 할 일",
        "Check the weather in Seoul and tell me if I need an umbrella." => {
            "서울 날씨를 확인하고 우산이 필요한지 알려 줘."
        }
        "Sites it may use, one a line" => "사용할 수 있는 사이트 (한 줄에 하나)",
        "weather.example" => "weather.example",
        "How often" => "반복",
        "Every day" => "매일",
        "Weekdays" => "평일",
        "Certain days of the week" => "특정 요일",
        "Once" => "한 번만",
        "At" => "시간",
        "On the days" => "요일",
        "On the date (for Once)" => "날짜 (한 번만 실행할 때)",
        "Save" => "저장",
        // Notifications.
        "{} needs your approval" => "{}에 승인이 필요합니다",
        "{} finished" => "{} 완료",
        "{} stopped" => "{} 중지됨",
        "{} did not finish" => "{}을(를) 끝내지 못했습니다",
        "{} did not start" => "{}을(를) 시작하지 못했습니다",
        "{} was missed" => "{}을(를) 놓쳤습니다",
        "Sid was not able to start it at its time, so it was not run." => {
            "예정된 시간에 Sid가 시작하지 못해 실행되지 않았습니다."
        }
        // What waits for a yes.
        "Click a button" => "버튼 클릭",
        "Type into the page" => "페이지에 입력",
        "Press keys" => "키 입력",
        "Choose an option" => "옵션 선택",
        "Drag on the page" => "페이지에서 드래그",
        "Attach a file" => "파일 첨부",
        "Click something that goes through" => "진행·전송되는 항목 클릭",
        "A payment or an order" => "결제 또는 주문",
        "Signing in or out" => "로그인 또는 로그아웃",
        "A deletion" => "삭제",
        "Sending or submitting" => "전송 또는 제출",
        "A password or an account setting" => "비밀번호 또는 계정 설정",
        "Agree to something that cannot be taken back" => "되돌릴 수 없는 작업에 동의",
        // How a run ended.
        "Stopped by you." => "사용자가 중지했습니다.",
        "Stopped because this window started another agent task." => {
            "이 창에서 다른 에이전트 작업을 시작해 중지되었습니다."
        }
        "The task needs you" => "작업에 사용자의 도움이 필요합니다",
        "The task went to a page outside its sites ({}), so it was stopped." => {
            "작업이 지정한 사이트 밖의 페이지({})로 이동해 중지되었습니다."
        }
        "A scheduled task is running in this window. Ask again when it has finished." => {
            "이 창에서 예약된 작업이 실행 중입니다. 끝난 뒤에 다시 요청하세요."
        }
        "The task used up the tokens a scheduled task may use." => {
            "작업이 예약 작업에 허용된 토큰을 모두 사용했습니다."
        }
        "This run is not a scheduled task." => "이 실행은 예약 작업이 아닙니다.",
        "Sid was closed while the task was running." => {
            "작업이 실행되는 동안 Sid가 종료되었습니다."
        }
        // On a run's page in the Runs history.
        "Result of the scheduled task" => "예약된 작업의 결과",
        "Pages it visited" => "방문한 페이지",
        _ => return None,
    })
}

fn routines(english: &str) -> Option<&'static str> {
    Some(match english {
        // The group in Settings > Agent.
        "Recorded routines" => "기록한 루틴",
        "Record steps from a page's menu, then do them again here. A replay goes step by step in front of you, and waits where you must press or type yourself: payments, sign-ins, deletions, messages and secret fields. Passwords, card numbers and codes are never recorded. When a step cannot be done, the agent finishes the rest." => {
            "페이지 메뉴에서 단계를 기록한 뒤 여기에서 다시 실행할 수 있습니다. 다시 실행은 단계별로 눈앞에서 진행되며, 결제, 로그인, 삭제, 메시지 전송, 보안 입력란처럼 직접 누르거나 입력해야 하는 곳에서는 기다립니다. 비밀번호, 카드 번호, 인증 코드는 기록되지 않습니다. 실행할 수 없는 단계가 있으면 나머지는 에이전트가 이어서 처리합니다."
        }
        "Import a routine" => "루틴 가져오기",
        "Paste a routine that was exported from Sid. Anything typed into a secret field is left out." => {
            "Sid에서 내보낸 루틴을 붙여넣으세요. 보안 입력란에 입력한 내용은 포함되지 않습니다."
        }
        "Import" => "가져오기",
        "Replay" => "다시 실행",
        "Turn into a prompt" => "프롬프트로 변환",
        "Export" => "내보내기",
        "Export a routine" => "루틴 내보내기",
        "Copy this text to keep the routine or send it. It holds no password, card number or code." => {
            "이 텍스트를 복사해 루틴을 보관하거나 공유하세요. 비밀번호, 카드 번호, 인증 코드는 들어 있지 않습니다."
        }
        "Rename" => "이름 바꾸기",
        "Rename a routine" => "루틴 이름 바꾸기",
        "Routine name" => "루틴 이름",
        "Routine as text" => "텍스트로 된 루틴",
        "Paste the routine here" => "여기에 루틴을 붙여넣으세요",
        "{} step · {}" => "{}단계 · {}",
        "{} steps · {}" => "{}단계 · {}",
        "Cancel" => "취소",
        // The page menu.
        "Record Steps" => "단계 기록",
        "Stop Recording Steps" => "단계 기록 중지",
        // Recording and replaying.
        "Recording steps" => "단계 기록 중",
        "Stop" => "중지",
        "Steps on {}" => "{}의 단계",
        "Steps recorded" => "단계를 기록했습니다",
        "{} was saved in Settings > Agent." => "{}을(를) 설정 > 에이전트에 저장했습니다.",
        "Steps were not saved" => "단계를 저장하지 못했습니다",
        "Delete a recorded routine in Settings > Agent first." => {
            "먼저 설정 > 에이전트에서 기록한 루틴을 삭제하세요."
        }
        "Nothing was done on the page while recording." => {
            "기록하는 동안 페이지에서 한 일이 없습니다."
        }
        "All the steps were done." => "모든 단계를 실행했습니다.",
        "{} could not finish" => "{}을(를) 끝내지 못했습니다",
        "The page did not load." => "페이지를 불러오지 못했습니다.",
        "The page could not be opened." => "페이지를 열 수 없습니다.",
        "“{}” was not found on the page." => "페이지에서 “{}”을(를) 찾지 못했습니다.",
        "{}: press it yourself to go on" => "{}: 계속하려면 직접 누르세요",
        "Type it yourself to go on" => "계속하려면 직접 입력하세요",
        "Type it yourself, then press Enter or Tab" => {
            "직접 입력한 뒤 Enter 또는 Tab 키를 누르세요"
        }
        "Press Enter yourself to go on" => "계속하려면 직접 Enter 키를 누르세요",
        "“{}” could not be typed into." => "“{}”에 입력할 수 없습니다.",
        "“{}” is not one of the choices of “{}”." => {
            "“{}”은(는) “{}”의 선택 항목이 아닙니다."
        }
        "Nobody pressed it in time." => "제때 누르지 않아 중지되었습니다.",
        "Replaying: step {} of {}" => "다시 실행 중: {}/{}단계",
        // The prompt a routine becomes.
        "I was repeating the steps I recorded as “{}”, and the step {} could not be done: {}. Carry on from there and finish the steps that are left." => {
            "“{}”로 기록한 단계를 다시 실행하던 중 {}번째 단계를 할 수 없었습니다: {}. 그 단계부터 이어서 남은 단계를 마무리해 줘."
        }
        "Do these steps on the web in this order, as I did them in “{}”." => {
            "“{}”에서 내가 한 것처럼 웹에서 아래 단계를 순서대로 진행해 줘."
        }
        "Open {}" => "{} 열기",
        "Click “{}”" => "“{}” 클릭",
        "Type “{}” into “{}”" => "“{}”에 “{}” 입력",
        "Ask me to type what goes into “{}” myself, and wait for me" => {
            "“{}”에 들어갈 내용은 내가 직접 입력할 수 있게 요청하고 기다려 줘"
        }
        "Choose “{}” in “{}”" => "“{}”에서 “{}” 선택",
        "Scroll to the part of the page I scrolled to" => {
            "내가 스크롤했던 위치까지 페이지를 스크롤"
        }
        "Wait {} seconds" => "{}초 기다리기",
        "Press {}" => "{} 키 누르기",
        "Stop and ask me before paying, signing in, deleting or sending anything." => {
            "결제, 로그인, 삭제, 전송을 하기 전에는 멈추고 먼저 물어봐 줘."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    /// The words the policy hands out as English (`Ask::words`, `Sensitivity::words`) are looked
    /// up as sentences, so each needs its entry.
    #[test]
    fn what_a_run_waits_for_has_its_korean() {
        use browser_core::{Ask, Sensitivity};
        for ask in [
            Ask::Click,
            Ask::Type,
            Ask::Key,
            Ask::Choose,
            Ask::Drag,
            Ask::Upload,
            Ask::Committing,
        ] {
            assert!(word(ask.words()).is_some(), "{}", ask.words());
        }
        for kind in [
            Sensitivity::Payment,
            Sensitivity::Login,
            Sensitivity::Delete,
            Sensitivity::Send,
            Sensitivity::Account,
        ] {
            assert!(word(kind.words()).is_some(), "{}", kind.words());
        }
    }
}
