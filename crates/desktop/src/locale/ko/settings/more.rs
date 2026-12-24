//! Texts of the Settings pages that drawing the pages once does not reach (another state of a
//! page, a row that shows only on one system, a reason a saved sign-in is flagged), the messages of
//! the status line of Settings, and the sentences of that line that have a name or a path in them.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // Accessibility.
        "{} (default {})" => "{} (기본값: {})",
        // The search over the rows of Settings.
        "No settings match “{}”." => "“{}”에 해당하는 설정이 없습니다.",
        "1 section matches “{}”" => "1개 섹션 일치: “{}”",
        "{} sections match “{}”" => "{}개 섹션 일치: “{}”",
        "Go to {}" => "이동: {}",
        // History and Bookmarks, a part of a long list at a time.
        "Show more" => "더 보기",
        // You and the Agent.
        "Beside the page in this window (Ctrl+K)." => "이 창에서 페이지 옆에 표시됩니다(Ctrl+K).",
        "Off: the agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar are hidden, and no model is called." => {
            "꺼짐: 에이전트 패널, 풀 에이전트, 올가미, AI로 탭 그룹 만들기, 주소창에서 묻기가 숨겨지고 모델도 호출되지 않습니다."
        }
        "Nothing" => "없음",
        "status|Set" => "설정됨",
        "Alt twice" => "Alt 두 번",
        "Meta twice" => "Meta 두 번",
        // Sign-in and autofill.
        "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} site." => {
            "HTTPS 페이지가 전송한 로그인 정보를 저장하도록 제안하고, 새 로그인 정보에는 강력한 비밀번호를 제안합니다. 사이트 {}곳에서는 제안하지 않습니다."
        }
        "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} sites." => {
            "HTTPS 페이지가 전송한 로그인 정보를 저장하도록 제안하고, 새 로그인 정보에는 강력한 비밀번호를 제안합니다. 사이트 {}곳에서는 제안하지 않습니다."
        }
        "{} passwords to change" => "비밀번호 {}개 변경 필요",
        "Weak password: one of the first ones guessed" => {
            "취약한 비밀번호: 가장 먼저 추측되는 비밀번호 중 하나입니다"
        }
        "Weak password: shorter than 8 characters" => "취약한 비밀번호: 8자보다 짧습니다",
        "Weak password: one kind of character" => "취약한 비밀번호: 한 종류의 문자만 사용했습니다",
        "Found in a data breach: change it" => "데이터 유출에서 발견됨: 변경하세요",
        "Reused: another saved sign-in has this password" => {
            "재사용됨: 저장된 다른 로그인 정보에도 이 비밀번호가 있습니다"
        }
        "Reused: {} other saved sign-ins have this password" => {
            "재사용됨: 저장된 다른 로그인 정보 {}개에도 이 비밀번호가 있습니다"
        }
        // Connected apps and plugins.
        "Enable" => "사용",
        "Imported" => "가져온 항목",
        "Remove this imported skill?" => "가져온 스킬을 삭제할까요?",
        // System pages.
        "Chromium interface frame" => "Chromium 인터페이스 프레임",
        "The address is listed for reference." => "참고용으로 주소를 표시합니다.",
        "On at 127.0.0.1:{}: programs on this computer can drive Sid" => {
            "127.0.0.1:{}에서 켜짐: 이 컴퓨터의 프로그램이 Sid를 제어할 수 있습니다"
        }
        "Set by your organization." => "조직에서 설정했습니다.",
        "Restart Sid to apply this change." => "이 변경사항을 적용하려면 Sid를 다시 시작하세요.",
        "The computer's network settings. A profile's own proxy is set in Profiles." => {
            "컴퓨터의 네트워크 설정입니다. 프로필별 프록시는 ‘프로필’에서 설정합니다."
        }
        // Diary and runs.
        "{} session" => "{} 세션",
        "Full Agent" => "풀 에이전트",
        "Agent Panel" => "에이전트 패널",
        "Completed" => "완료됨",
        "Failed" => "실패",
        "Stopped" => "중지됨",
        "Delete this day" => "이 날짜 삭제",
        "Delete this day’s orders?" => "이 날짜의 지시를 삭제할까요?",
        "iPhone" => "iPhone",
        "Untitled run" => "제목 없는 실행",
        "No runs kept yet" => "저장된 실행 기록이 아직 없습니다",
        "Each agent run's task, steps and screens appear here." => {
            "에이전트가 실행할 때마다 작업, 단계, 화면이 여기에 표시됩니다."
        }
        "{} · {} step" => "{} · {}단계",
        "{} · {} steps" => "{} · {}단계",
        "No such run" => "해당 실행 기록이 없습니다",
        "This run kept no steps." => "이 실행에는 저장된 단계가 없습니다.",
        "Screen at step {}" => "{}단계의 화면",
        "Step {} · {}" => "{}단계 · {}",
        "Where the run ended" => "실행이 끝난 화면",
        "Last screen" => "마지막 화면",
        // Downloads, history and bookmarks.
        "Use Downloads" => "다운로드 폴더 사용",
        "Open certain file types automatically after downloading" => {
            "다운로드 후 특정 파일 형식 자동으로 열기"
        }
        "Clear" => "삭제",
        "No installed extensions" => "설치된 확장 프로그램이 없습니다",
        "Yesterday" => "어제",
        "{} bookmarks" => "북마크 {}개",
        "Always open this type" => "이 형식은 항상 열기",
        "Future downloads of this type will open in the system’s default app." => {
            "앞으로 이 형식의 다운로드는 시스템 기본 앱에서 열립니다."
        }
        "Resume" => "다시 시작",
        "Retry" => "다시 시도",
        "Show in Folder" => "폴더에서 보기",
        "Waiting for your answer" => "응답 대기 중",
        "Paused" => "일시중지됨",
        "Waiting" => "대기 중",
        "{}% downloaded" => "{}% 다운로드됨",
        "Downloading" => "다운로드 중",
        "Complete" => "완료",
        "Canceled" => "취소됨",
        "Interrupted" => "중단됨",
        // Languages, search and the blocker.
        "Move up" => "위로 이동",
        "Inactive shortcuts" => "비활성 바로가기",
        "Sites you visited that have a search of their own." => {
            "직접 검색 기능을 제공하는, 방문한 사이트입니다."
        }
        "Activate" => "활성화",
        "Default · {} — {}" => "기본 · {} — {}",
        "Nothing yet" => "아직 없음",
        "Last checked {}." => "마지막 확인: {}.",
        "Reset to default" => "기본값으로 초기화",
        // Relative moments, as Settings words them.
        "now" => "방금",
        "yesterday" => "어제",
        "1 second ago" => "1초 전",
        "{} seconds ago" => "{}초 전",
        "1 minute ago" => "1분 전",
        "{} minutes ago" => "{}분 전",
        "1 hour ago" => "1시간 전",
        "{} hours ago" => "{}시간 전",
        "1 day ago" => "1일 전",
        "{} days ago" => "{}일 전",
        "1 week ago" => "1주 전",
        "{} weeks ago" => "{}주 전",
        "1 month ago" => "1개월 전",
        "{} months ago" => "{}개월 전",
        "1 year ago" => "1년 전",
        "{} years ago" => "{}년 전",
        "last week" => "지난주",
        "last month" => "지난달",
        "last year" => "작년",
        // You and the Agent: the model key card and the model list.
        "Open Folder" => "폴더 열기",
        "Paste a new {} key to replace it" => "교체할 새 {} 키를 붙여넣으세요",
        "Paste your {} key" => "{} 키를 붙여넣으세요",
        "Remove the {} key" => "{} 키 삭제",
        "The key is checked with {} once, then kept in the system's credential store on this {}, where the agent reads it. Nothing goes to a server of Sid's." => {
            "키는 {0}에서 한 번 확인한 뒤, 이 {1}의 시스템 자격 증명 저장소에 보관되며 에이전트는 거기에서 읽습니다. Sid의 서버로는 아무것도 전송되지 않습니다."
        }
        "Mac" => "Mac",
        "computer" => "컴퓨터",
        "Model key" => "모델 키",
        "Model provider" => "모델 제공업체",
        "Choose a model" => "모델 선택",
        "Search models" => "모델 검색",
        "Loading" => "불러오는 중",
        "Models" => "모델",
        // Memory Vault.
        "Writes a one-line memo for each file that has none, by reading it and asking the model. Locked files and memos you wrote are left alone." => {
            "설명이 없는 각 파일을 읽고 모델에 물어 한 줄 설명을 작성합니다. 잠긴 파일과 직접 작성한 설명은 그대로 둡니다."
        }
        "Add note" => "메모 추가",
        "Analyze" => "분석",
        "Filter by name, memo or words" => "이름, 설명 또는 단어로 필터링",
        "Clear the filter" => "필터 지우기",
        "The agent never reads a private note: it asks you in the chat before it types one into a page. A locked file is attached only after you say yes there." => {
            "에이전트는 비공개 메모를 읽지 않습니다. 비공개 메모를 페이지에 입력하기 전에 채팅에서 먼저 묻습니다. 잠긴 파일은 채팅에서 허락한 뒤에만 첨부됩니다."
        }
        "What the agent may draw on for you in this profile." => {
            "에이전트가 이 프로필에서 작업할 때 참고할 수 있는 자료입니다."
        }
        "What the agent may draw on for you in the “{}” profile." => {
            "에이전트가 “{}” 프로필에서 작업할 때 참고할 수 있는 자료입니다."
        }
        "Every profile keeps a vault of its own, so what is kept here is never seen by the agent in another profile’s windows. Paste text as a note, or import files and whole folders: a file keeps its folder and its name, so a form is handed “Stanley Wang.pdf”, not a renamed copy. The agent reads a note’s words and each file’s path and memo (one line on what the file is, which it chooses the file by). It never reads inside a file. Analyze writes the memos for you." => {
            "프로필마다 보관함이 따로 있으므로, 여기에 보관된 내용은 다른 프로필의 창에서는 에이전트에게 보이지 않습니다. 텍스트는 메모로 붙여넣고, 파일과 폴더는 통째로 가져올 수 있습니다. 파일은 폴더와 이름이 그대로 유지되므로, 양식에는 이름이 바뀐 사본이 아니라 “Stanley Wang.pdf”가 전달됩니다. 에이전트는 메모의 내용과 각 파일의 경로 및 설명(파일이 무엇인지 한 줄로 적은 글로, 에이전트가 파일을 고를 때 이를 참고합니다)을 읽으며, 파일 안의 내용은 읽지 않습니다. 설명은 분석 기능이 대신 작성해 줍니다."
        }
        // The model key's status, and what the page's script is refused.
        "Not set. The agent runs on your own OpenRouter key, or an OpenAI key: paste one below." => {
            "설정되지 않았습니다. 에이전트는 사용자의 OpenRouter 키나 OpenAI 키로 실행됩니다. 아래에 키를 붙여넣으세요."
        }
        "The agent runs on your {} key, {}." => "에이전트는 사용자의 {} 키({})로 실행됩니다.",
        "Your OpenAI key, {}, is kept too, and is used if OpenRouter's is removed." => {
            "OpenAI 키({})도 함께 보관되며, OpenRouter 키를 삭제하면 이 키를 사용합니다."
        }
        // The plans: a Claude or ChatGPT plan run through its own program.
        "Claude or ChatGPT plan" => "Claude 또는 ChatGPT 요금제",
        "Use a plan you already pay for, through its own program on this computer: Claude Code or Codex. Sid starts that program for each model call, so your sign-in stays with it and Sid never sees it." => {
            "이미 결제 중인 요금제를 이 컴퓨터에 있는 전용 프로그램(Claude Code 또는 Codex)으로 사용합니다. Sid는 모델을 호출할 때마다 그 프로그램을 실행하므로, 로그인 정보는 프로그램에만 남고 Sid에는 보이지 않습니다."
        }
        "Claude runs the Claude model chosen below, or Sonnet when none is. ChatGPT runs the model Codex is set to, unless an OpenAI model is chosen below. Web search, pictures and the stronger model for a stuck step need an OpenRouter or OpenAI key, and the checks of the screen use the key when one is kept. Your plan's own limits and terms apply, as when you use its program yourself." => {
            "Claude는 아래에서 고른 Claude 모델로 실행되며, 고르지 않았다면 Sonnet으로 실행됩니다. ChatGPT는 아래에서 OpenAI 모델을 고르지 않는 한 Codex에 설정된 모델로 실행됩니다. 웹 검색, 그림, 막힌 단계를 위한 더 강한 모델은 OpenRouter나 OpenAI 키가 있어야 하며, 화면 확인에는 키가 보관되어 있으면 그 키를 사용합니다. 요금제의 사용 한도와 약관은 해당 프로그램을 직접 쓸 때와 똑같이 적용됩니다."
        }
        "A model server of your own is set, so it takes every call and the plan is not used." => {
            "직접 운영하는 모델 서버가 설정되어 있어 모든 호출을 그 서버가 처리하며, 요금제는 사용되지 않습니다."
        }
        "Use this plan" => "이 요금제 사용",
        "Stop using this plan" => "이 요금제 사용 중지",
        "Check again" => "다시 확인",
        "Looking for {}…" => "{} 확인 중…",
        "{} was not found on this computer. Install it, sign in with “{}”, then check again." => {
            "이 컴퓨터에서 {}을(를) 찾을 수 없습니다. 설치하고 “{}” 명령으로 로그인한 뒤 다시 확인하세요."
        }
        "{} is there, but you are not signed in. Run “{}” in a terminal, then check again." => {
            "{}이(가) 있지만 로그인되어 있지 않습니다. 터미널에서 “{}” 명령을 실행한 뒤 다시 확인하세요."
        }
        "Signed in with {} {}." => "로그인됨: {} {}",
        "Signed in with your {} plan." => "로그인됨: {} 요금제",
        "{} is signed in with an API key, not a plan: its calls are billed to that key." => {
            "{}은(는) 요금제가 아니라 API 키로 로그인되어 있어, 호출 요금이 그 키로 청구됩니다."
        }
        "{} could not be checked: {}" => "{}을(를) 확인하지 못했습니다: {}",
        "The agent runs on your {} plan. A key is used when you stop using the plan." => {
            "에이전트는 사용자의 {} 요금제로 실행됩니다. 요금제 사용을 중지하면 키를 사용합니다."
        }
        "The plans were not asked for." => "요금제를 요청하지 않았습니다.",
        "Open Settings to change this preference." => "이 환경설정을 변경하려면 설정을 여세요.",
        "The agent is unavailable in private windows." => {
            "시크릿 창에서는 에이전트를 사용할 수 없습니다."
        }
        "The model list was not asked for." => "모델 목록을 요청하지 않았습니다.",
        "No key was given." => "키가 입력되지 않았습니다.",
        "No key was named." => "키 이름이 지정되지 않았습니다.",
        "That folder is not one of Sid's." => "해당 폴더는 Sid의 폴더가 아닙니다.",
        "Choose on or off." => "켜기 또는 끄기를 선택하세요.",
        "Score 0" => "점수 0",
        // The pages under System, drawn in GPUI.
        "Unavailable" => "사용할 수 없음",
        "Available" => "사용 가능",
        "Embedded Chromium page" => "내장 Chromium 페이지",
        "Score {}" => "점수 {}",
        "Score {} · click to try again" => "점수 {} · 클릭하면 다시 시도합니다",
        // Profile transfer, updates and the warning about dangerous sites (second pass: the texts
        // the other work had written when this was done; those that are built with parts in them
        // are told where they are made).
        "A private window does not keep what it is given. Import in a regular window." => {
            "시크릿 창은 가져온 데이터를 보관하지 않습니다. 일반 창에서 가져오세요."
        }
        "Profile data merged." => "프로필 데이터를 병합했습니다.",
        "Encrypted copy saved with bookmarks, history, reading list, shortcuts and settings. Cookies, saved passwords, cards and the Vault are not in it." => {
            "북마크, 방문 기록, 읽기 목록, 바로가기, 설정이 포함된 암호화된 사본을 저장했습니다. 쿠키, 저장된 비밀번호, 카드, 보관함은 포함되지 않습니다."
        }
        "Encrypted copy saved with bookmarks, history, reading list and shortcuts. A private window has no settings of its own to export." => {
            "북마크, 방문 기록, 읽기 목록, 바로가기가 포함된 암호화된 사본을 저장했습니다. 시크릿 창에는 내보낼 설정이 없습니다."
        }
        "Replace this profile’s data?" => "이 프로필의 데이터를 교체할까요?",
        "Replace" => "교체",
        "Nothing was imported. This profile is as it was." => {
            "가져온 항목이 없습니다. 이 프로필은 이전 그대로입니다."
        }
        "It has no settings, so this profile’s settings stay." => {
            "사본에는 설정이 없으므로 이 프로필의 설정은 그대로 유지됩니다."
        }
        "Its settings and keyboard shortcuts replace this profile’s too." => {
            "사본의 설정과 키보드 단축키도 이 프로필의 것을 대체합니다."
        }
        "Cookies and saved passwords are not touched. This cannot be undone." => {
            "쿠키와 저장된 비밀번호는 변경되지 않습니다. 이 작업은 되돌릴 수 없습니다."
        }
        "The copy was merged into this profile. Settings you had already changed were kept." => {
            "사본을 이 프로필에 병합했습니다. 이미 변경한 설정은 유지되었습니다."
        }
        "The copy’s bookmarks, history, reading list and shortcuts were merged into this profile. The copy has no settings, so yours are as they were." => {
            "사본의 북마크, 방문 기록, 읽기 목록, 바로가기를 이 프로필에 병합했습니다. 사본에는 설정이 없으므로 기존 설정은 그대로입니다."
        }
        "This profile now has the copy’s data and settings." => {
            "이 프로필에 이제 사본의 데이터와 설정이 적용되었습니다."
        }
        "This profile’s bookmarks, history, reading list and shortcuts were replaced by the copy’s. The copy has no settings, so yours are as they were." => {
            "이 프로필의 북마크, 방문 기록, 읽기 목록, 바로가기를 사본의 것으로 교체했습니다. 사본에는 설정이 없으므로 기존 설정은 그대로입니다."
        }
        " Keyboard shortcuts apply the next time Sid starts." => {
            " 키보드 단축키는 Sid를 다시 시작하면 적용됩니다."
        }
        "The passphrase did not unlock this archive, or the file was changed." => {
            "암호로 이 아카이브를 열 수 없거나 파일이 변경되었습니다."
        }
        "The settings in this archive could not be read." => {
            "이 아카이브의 설정을 읽을 수 없습니다."
        }
        "This profile's settings could not be read." => "이 프로필의 설정을 읽을 수 없습니다.",
        "Chromium would not let Sid look through the cookies." => {
            "Chromium에서 Sid가 쿠키를 검색하도록 허용하지 않았습니다."
        }
        "Chromium has no cookie store for this profile." => {
            "이 프로필에는 Chromium 쿠키 저장소가 없습니다."
        }
        "No newer published Sid release was found." => "게시된 새 Sid 릴리스를 찾지 못했습니다.",
        "There is no earlier copy of Sid to go back to." => "되돌아갈 이전 Sid 사본이 없습니다.",
        "Go back to Sid {}?" => "Sid {}(으)로 돌아갈까요?",
        "Sid restarts into the earlier copy and this version is deleted. Your settings, bookmarks and history stay, though anything a newer version added may be ignored." => {
            "Sid가 이전 사본으로 다시 시작되고 이 버전은 삭제됩니다. 설정, 북마크, 방문 기록은 유지되지만 새 버전에서 추가된 항목은 무시될 수 있습니다."
        }
        "The earlier copy of Sid is damaged, so Sid did not go back to it." => {
            "이전 Sid 사본이 손상되어 되돌아가지 않았습니다."
        }
        "Going back to an earlier version is not available on Windows." => {
            "Windows에서는 이전 버전으로 돌아갈 수 없습니다."
        }
        "This build of Sid has an unreadable update key, so it refuses every update. Download the release from the releases page instead." => {
            "이 Sid 빌드의 업데이트 키를 읽을 수 없어 모든 업데이트를 거부합니다. 대신 릴리스 페이지에서 릴리스를 다운로드하세요."
        }
        "Sid did not install this update: the release has no signature (SHA256SUMS.sig), so it cannot be traced to Sid’s release key." => {
            "Sid가 이 업데이트를 설치하지 않았습니다. 릴리스에 서명(SHA256SUMS.sig)이 없어 Sid의 릴리스 키로 확인할 수 없습니다."
        }
        "Sid did not install this update: the release’s signature file is damaged. It is not a 64-byte Ed25519 signature." => {
            "Sid가 이 업데이트를 설치하지 않았습니다. 릴리스의 서명 파일이 손상되었습니다. 64바이트 Ed25519 서명이 아닙니다."
        }
        "Sid did not install this update: its signature does not match Sid’s release key, so it may not come from the Sid release process." => {
            "Sid가 이 업데이트를 설치하지 않았습니다. 서명이 Sid의 릴리스 키와 일치하지 않아 Sid의 릴리스 절차에서 만들어진 것이 아닐 수 있습니다."
        }
        "Could not download the Sid release signature." => {
            "Sid 릴리스 서명을 다운로드할 수 없습니다."
        }
        "The Sid release signature could not be read." => "Sid 릴리스 서명을 읽을 수 없습니다.",
        "The Sid release checksums could not be read." => "Sid 릴리스 체크섬을 읽을 수 없습니다.",
        "Sid installs an update only when its checksums are signed with Sid’s release key, and refuses one that is not." => {
            "Sid는 체크섬이 Sid의 릴리스 키로 서명된 업데이트만 설치하며, 그렇지 않은 업데이트는 거부합니다."
        }
        "Deceptive site ahead" => "사기 사이트 주의",
        "Malware ahead" => "멀웨어 주의",
        "Attackers on <strong>{}</strong> may trick you into doing something dangerous, like installing software or revealing your personal information, such as passwords, phone numbers or credit cards." => {
            "<strong>{}</strong>의 공격자가 소프트웨어를 설치하게 하거나 비밀번호, 전화번호, 신용카드 같은 개인 정보를 알아내는 등 위험한 행동을 하도록 속일 수 있습니다."
        }
        "<strong>{}</strong> is known to spread harmful software. Attackers may install programs on your computer that steal your information or damage your files." => {
            "<strong>{}</strong>은(는) 악성 소프트웨어를 퍼뜨리는 것으로 알려져 있습니다. 공격자가 컴퓨터에 정보를 훔치거나 파일을 손상시키는 프로그램을 설치할 수 있습니다."
        }
        "Back to safety" => "안전한 페이지로 돌아가기",
        "Visit this site anyway" => "그래도 이 사이트 방문",
        "Sid stopped this page because its address is on a public list of dangerous sites. The list is kept on this computer, and the addresses you visit are not sent anywhere. You can turn the warning off in Settings, under Privacy and Security." => {
            "이 페이지의 주소가 공개된 위험 사이트 목록에 있어 Sid가 페이지를 차단했습니다. 목록은 이 컴퓨터에 보관되며, 방문하는 주소는 어디로도 전송되지 않습니다. 설정의 개인정보 및 보안에서 경고를 끌 수 있습니다."
        }
        "This address is too long to open from here." => {
            "이 주소는 너무 길어서 여기에서 열 수 없습니다."
        }
        "This is not a warning Sid can show." => "Sid에서 표시할 수 있는 경고가 아닙니다.",
        "Open the warning page again to go on to the site." => {
            "사이트로 계속 이동하려면 경고 페이지를 다시 여세요."
        }
        "{0} addresses from {1}, checked once a day." => {
            "{1}의 주소 {0}개, 하루에 한 번 확인합니다."
        }
        "Downloading {}…" => "{} 다운로드 중…",
        "{} are downloaded when Sid can; until then no page is warned about." => {
            "{}은(는) Sid가 받아 올 수 있을 때 다운로드하며, 그때까지는 어떤 페이지에도 경고하지 않습니다."
        }
        "Downloading URLhaus and OpenPhish…" => "URLhaus 및 OpenPhish 다운로드 중…",
        "URLhaus and OpenPhish are downloaded when Sid can; until then no page is warned about." => {
            "URLhaus와 OpenPhish는 Sid가 다운로드할 수 있을 때 받아 오며, 그때까지는 어떤 페이지에도 경고하지 않습니다."
        }
        "not reachable" => "연결할 수 없음",
        "too big or cut short" => "너무 크거나 중간에 끊김",
        "too short to be a feed" => "피드로 보기에는 너무 짧음",
        "no addresses in it" => "주소가 없음",
        "Reading aloud" => "소리 내어 읽는 중",
        // The small pages of Sid.
        "Page Source" => "페이지 소스",
        "QR Code" => "QR 코드",
        "QR code for this page" => "이 페이지의 QR 코드",
        "This page is no longer available" => "이 페이지는 더 이상 사용할 수 없습니다",
        "Open Settings to change this preference" => "이 환경설정을 변경하려면 설정을 여세요",
        "Page not available" => "페이지를 사용할 수 없습니다",
        "is not a Sid address." => "은(는) Sid 주소가 아닙니다.",
        // The status line of Settings.
        "Bookmarks updated." => "북마크를 업데이트했습니다.",
        "The bookmarks changed meanwhile: nothing was done." => {
            "그 사이 북마크가 변경되어 아무 작업도 하지 않았습니다."
        }
        "The download could not be started again." => "다운로드를 다시 시작할 수 없습니다.",
        "File imported into the Memory Vault." => "파일을 메모리 보관함으로 가져왔습니다.",
        "Skill imported. Enable it to use it on the next run." => {
            "스킬을 가져왔습니다. 다음 실행에서 사용하려면 사용 설정하세요."
        }
        "Remove a skill before adding another." => "다른 스킬을 추가하려면 먼저 스킬을 삭제하세요.",
        "Choose a folder with a Unicode path." => "경로가 유니코드인 폴더를 선택하세요.",
        "This folder is unavailable." => "이 폴더를 사용할 수 없습니다.",
        "Secure DNS updated for Sid." => "Sid의 보안 DNS를 업데이트했습니다.",
        "Word sent to the browser’s dictionary." => "단어를 브라우저 사전으로 보냈습니다.",
        "The browser’s dictionary is unavailable." => "브라우저 사전을 사용할 수 없습니다.",
        "Autoplay changes when Sid starts again." => {
            "자동 재생 설정은 Sid를 다시 시작하면 적용됩니다."
        }
        "The shortcut changes when Sid starts again." => "단축키는 Sid를 다시 시작하면 변경됩니다.",
        "The new shortcut works now, in pages too." => {
            "새 단축키가 바로 적용됩니다. 페이지 안에서도 작동합니다."
        }
        "Keyboard shortcuts are back to their defaults." => "단축키가 기본값으로 돌아갔습니다.",
        "Keyboard shortcuts go back to their defaults when Sid starts again." => {
            "키보드 단축키는 Sid를 다시 시작하면 기본값으로 돌아갑니다."
        }
        "Sid’s language changes when Sid starts again." => {
            "Sid 표시 언어는 Sid를 다시 시작하면 변경됩니다."
        }
        "This build of Sid has no license files beside it." => {
            "이 Sid 빌드 옆에는 라이선스 파일이 없습니다."
        }
        "Start page shortcuts reset." => "시작 페이지 바로가기를 초기화했습니다.",
        "Selected browser data cleared." => "선택한 브라우저 데이터를 삭제했습니다.",
        "The MCP entry is on the clipboard." => "MCP 항목이 클립보드에 복사되었습니다.",
        "Other programs cannot use Sid on this platform yet." => {
            "이 플랫폼에서는 다른 프로그램이 아직 Sid를 사용할 수 없습니다."
        }
        "Password copied. It leaves the clipboard in a minute." => {
            "비밀번호를 복사했습니다. 1분 후 클립보드에서 삭제됩니다."
        }
        "Verification code copied." => "인증 코드를 복사했습니다.",
        "Checking saved passwords against known breaches…" => {
            "저장된 비밀번호를 알려진 유출 목록과 대조하는 중…"
        }
        "Selected saved entries cleared." => "선택한 저장 항목을 삭제했습니다.",
        "Saved entries updated." => "저장된 항목을 업데이트했습니다.",
        "Connections updated." => "연결을 업데이트했습니다.",
        "Check the values and try again." => "입력한 값을 확인한 뒤 다시 시도해 주세요.",
        "Stealth mode is on, but 1 window stays visible to screen capture, because macOS hides a window from capture only once. Open a new window and close the old one, or restart Sid." => {
            "스텔스 모드가 켜져 있지만 창 1개가 화면 캡처에 계속 표시됩니다. macOS는 창을 캡처에서 한 번만 숨길 수 있기 때문입니다. 새 창을 열고 이전 창을 닫거나 Sid를 다시 시작하세요."
        }
        "Stealth mode is on, but {} windows stay visible to screen capture, because macOS hides a window from capture only once. Open new windows and close the old ones, or restart Sid." => {
            "스텔스 모드가 켜져 있지만 창 {}개가 화면 캡처에 계속 표시됩니다. macOS는 창을 캡처에서 한 번만 숨길 수 있기 때문입니다. 새 창을 열고 이전 창을 닫거나 Sid를 다시 시작하세요."
        }
        _ => return None,
    })
}

/// The Korean for a message of the status line that has a name, a path or a reason in it, by its
/// English: what comes before and after the part that is the person's or the system's.
pub(super) fn message(english: &str) -> Option<String> {
    const PATTERNS: &[(&str, &str, &str)] = &[
        ("Command installed at ", ".", "{}에 명령을 설치했습니다."),
        (
            "Could not install the command (",
            ").",
            "명령을 설치할 수 없습니다({}).",
        ),
        (
            "Could not open the folder. ",
            "",
            "폴더를 열 수 없습니다. {}",
        ),
        (
            "Could not change capture exclusion. ",
            "",
            "화면 캡처 제외 설정을 변경할 수 없습니다. {}",
        ),
        (
            "Could not open the certificate manager. ",
            "",
            "인증서 관리자를 열 수 없습니다. {}",
        ),
        (
            "Bookmarks exported to ",
            ".",
            "북마크를 {}(으)로 내보냈습니다.",
        ),
        (
            "The bookmarks could not be exported: ",
            "",
            "북마크를 내보낼 수 없습니다: {}",
        ),
        (
            "Chromium could not apply ",
            ".",
            "Chromium에서 {}을(를) 적용할 수 없습니다.",
        ),
    ];
    PATTERNS.iter().find_map(|(start, end, korean)| {
        let middle = english.strip_prefix(start)?.strip_suffix(end)?;
        Some(korean.replace("{}", middle))
    })
}

#[cfg(test)]
mod tests {
    use super::message;

    #[test]
    fn messages_with_a_name_or_a_path_in_them_follow_their_pattern() {
        assert_eq!(
            message("Bookmarks exported to /Users/me/b.html.").as_deref(),
            Some("북마크를 /Users/me/b.html(으)로 내보냈습니다.")
        );
        assert_eq!(
            message("Could not install the command (denied).").as_deref(),
            Some("명령을 설치할 수 없습니다(denied).")
        );
        assert_eq!(
            message("Could not open the folder. No such file").as_deref(),
            Some("폴더를 열 수 없습니다. No such file")
        );
        assert_eq!(message("Something else entirely"), None);
    }
}
