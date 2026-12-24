//! Korean for the agent panel: its field, buttons, menus, cards and the lines it says of a run.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The panel: its field, its empty page and its menu of chats.
        "Sid" => "Sid",
        "Ask about this tab, or give a task" => "이 탭에 대해 묻거나 할 일 맡기기",
        "Type an answer, or ask something else" => "답을 입력하거나 다른 것 묻기",
        "Tell Sid something while it works" => "Sid가 작업하는 동안 전달할 말을 입력하세요",
        "Ask about this tab, or hand me a task." => "이 탭에 대해 묻거나 할 일을 맡겨 주세요.",
        // The menu of a tab group's label in the strip of tabs.
        "New Tab in Group" => "그룹에 새 탭",
        "Expand Group" => "그룹 펼치기",
        "Collapse Group" => "그룹 접기",
        "Find a page you visited before: start with @history" => {
            "전에 방문한 페이지 찾기: @history로 시작하세요"
        }
        "Write what you remember after @history, for example: @history the recipe I saw last week" => {
            "@history 뒤에 기억나는 내용을 적으세요. 예: @history 지난주에 본 레시피"
        }
        "There is no browsing history to look in yet." => "아직 찾아볼 방문 기록이 없습니다.",
        "Watch Sid work on the page and stop it anytime." => {
            "Sid가 페이지에서 작업하는 모습을 지켜보다가 언제든 중지할 수 있습니다."
        }
        "Find the best-reviewed option on this page and explain why." => {
            "이 페이지에서 평가가 가장 좋은 옵션을 찾고 그 이유를 설명해 주세요."
        }
        "Fill in this form with placeholder details and stop before submitting." => {
            "이 양식을 임의의 정보로 채우고, 제출하기 전에 멈춰 주세요."
        }
        "Summarize the key facts on this page." => "이 페이지의 핵심 내용을 요약해 주세요.",
        "No previous chats" => "이전 대화가 없습니다",
        "That chat could not be read." => "그 대화를 읽을 수 없습니다.",
        "Saving the agent’s logs to Downloads…" => {
            "에이전트 로그를 다운로드 폴더에 저장하는 중…"
        }
        "Logs saved to {}" => "로그를 {}에 저장했습니다",
        "Started from the command line in debug mode" => "디버그 모드에서 명령줄로 시작했습니다",
        "The logs could not be saved: {}" => "로그를 저장할 수 없습니다: {}",
        "Continue" => "계속",
        "Continue this task" => "이 작업 이어 하기",
        "Continue the task where you left off." => "이전에 하던 작업을 이어서 해 줘.",
        // The person's hand on the run's tab.
        "Take over" => "직접 하기",
        "Give back to Sid" => "Sid에게 돌려주기",
        "You have the tab. Sid waits until you give it back." => {
            "탭을 넘겨받았습니다. 돌려줄 때까지 Sid가 기다립니다."
        }
        "You gave the tab back to Sid." => "Sid에게 탭을 돌려주었습니다.",
        // What it asks before it does something.
        "Allow this call" => "이번 호출 허용",
        "Allow for this task" => "이번 작업에 허용",
        "Don’t allow" => "허용 안 함",
        // The card of a question that offers answers.
        "Recommended" => "추천",
        "Or type your own answer" => "또는 직접 답 입력",
        // The field's buttons and what they say.
        "Return sends. Shift+Return starts a new line." => {
            "Return으로 전송하고 Shift+Return으로 줄을 바꿉니다."
        }
        "Send" => "보내기",
        "Send to Sid while it works" => "작업 중인 Sid에게 보내기",
        "Stop Sid" => "Sid 중지",
        "The model that drives the page. The checks between its batches use the runner's decision model." => {
            "페이지를 조작하는 모델입니다. 작업 묶음 사이의 확인에는 실행기의 판단 모델을 사용합니다."
        }
        " It costs {} per 1M tokens." => " 비용은 1M 토큰당 {}입니다.",
        // How the agent sees the page, and how much it asks first.
        "How I see the page" => "페이지를 보는 방식",
        "Screen" => "화면",
        "Page" => "페이지",
        "Both" => "둘 다",
        "Image" => "이미지",
        "DOM" => "DOM",
        "Hybrid" => "하이브리드",
        "A screenshot at every step." => "단계마다 스크린샷을 사용합니다.",
        "The page's own controls, names and states, and no picture at all." => {
            "페이지의 컨트롤, 이름, 상태만 사용하고 이미지는 전혀 사용하지 않습니다."
        }
        "The page's controls and a picture at\nevery look." => {
            "살펴볼 때마다 페이지의 컨트롤과 이미지를 함께 사용합니다."
        }
        "This model does not read images, and the agent sends it a screenshot every step. Switch to Page, which sends none." => {
            "이 모델은 이미지를 읽지 못하는데 에이전트는 단계마다 스크린샷을 보냅니다. 스크린샷을 보내지 않는 ‘페이지’로 바꿔 주세요."
        }
        "Answers in words" => "텍스트 답변",
        "Quick" => "빠름",
        "Deep" => "심층",
        "Quick or deep, as the request needs." => {
            "요청에 따라 빠른 모델 또는 심층 모델을 사용합니다."
        }
        "The quick model, for a fast reply." => "빠른 응답을 위한 빠른 모델입니다.",
        "The deep model, for careful thought." => "신중하게 생각하는 심층 모델입니다.",
        "When I ask you first" => "먼저 묻는 기준",
        "Read" => "읽기",
        "Read only" => "읽기 전용",
        "Ask" => "묻기",
        "Ask first" => "먼저 묻기",
        "Auto" => "자동",
        "Asks before it agrees, submits or signs up" => "동의, 제출, 가입 전에 먼저 물어봄",
        "Decides by itself, within what you write" => "적은 내용 안에서 스스로 결정함",
        "Reads and searches. Never clicks or types" => "읽고 검색만 함. 클릭과 입력은 안 함",
        "Checks with you before each important step" => "중요한 단계마다 먼저 확인함",
        "Step by step" => "단계마다 확인",
        "Step by step: the agent checks with you before each important step, and every time before it agrees, submits or signs up for you." => {
            "단계마다 확인: 에이전트가 중요한 단계마다 먼저 확인하고, 대신 동의하거나 제출하거나 가입하기 전에는 매번 묻습니다."
        }
        "I check with you before each important step, and every time before I agree, submit or sign up for you." => {
            "중요한 단계마다 먼저 확인하고, 대신 동의하거나 제출하거나 가입하기 전에는 매번 묻습니다."
        }
        "Read only: the agent reads, scrolls, opens and searches pages, but never clicks, types or sends anything." => {
            "읽기 전용: 에이전트는 페이지를 읽고 스크롤하고 열고 검색하지만, 클릭하거나 입력하거나 무언가를 보내지는 않습니다."
        }
        "Ask first: the agent asks before it agrees, certifies, submits or signs up for you, and remembers a yes for that site." => {
            "먼저 묻기: 에이전트가 대신 동의하거나 인증하거나 제출하거나 가입하기 전에 먼저 묻고, 허락한 내용은 해당 사이트에서 기억합니다."
        }
        "Auto: you hand the agent every decision; what you write is the only limit." => {
            "자동: 모든 결정을 에이전트에게 맡기며, 사용자가 쓴 내용만이 유일한 제한입니다."
        }
        "I read, scroll, open and search pages for you, but never click, type or send anything." => {
            "페이지를 읽고 스크롤하고 열고 검색하지만, 클릭하거나 입력하거나 무언가를 보내지는 않습니다."
        }
        "I check with you before I agree, certify, submit or sign up for you, and remember a yes for that site." => {
            "대신 동의하거나 인증하거나 제출하거나 가입하기 전에 먼저 확인하고, 허락하신 내용은 해당 사이트에서 기억합니다."
        }
        "I make every decision. What you write is the only limit." => {
            "모든 결정을 제가 내립니다. 사용자가 쓴 내용만이 유일한 제한입니다."
        }
        "Held while a run is on: it applies to the next one." => {
            "실행 중에는 바꿀 수 없으며, 다음 실행부터 적용됩니다."
        }
        // The list of models, and what is known of the one chosen.
        "Search {} models" => "모델 {}개 검색",
        "Could not load the models: {}" => "모델을 불러오지 못했습니다: {}",
        "Showing the last list fetched: {}" => "마지막으로 가져온 목록을 표시합니다: {}",
        "Only models that read images" => "이미지를 읽는 모델만",
        "The agent sends a screenshot every step, so the driving model has to read images." => {
            "에이전트가 단계마다 스크린샷을 보내므로, 조작을 맡는 모델은 이미지를 읽을 수 있어야 합니다."
        }
        "Fetch the list from OpenRouter again" => "OpenRouter에서 목록을 다시 가져오기",
        "No model matches." => "맞는 모델이 없습니다.",
        "{} today" => "오늘 {}",
        "Spent on OpenRouter today: {}" => "오늘 OpenRouter에서 쓴 금액: {}",
        "This week {} · This month {}" => "이번 주 {} · 이번 달 {}",
        "{} left on this key" => "이 키의 남은 한도: {}",
        "This chat: {}" => "이 대화: {}",
        "Opens each call and its cost on OpenRouter." => "OpenRouter에서 호출별 비용을 엽니다.",
        "Opens your credit on OpenRouter." => "OpenRouter의 크레딧 화면을 엽니다.",
        "{} left" => "{} 남음",
        "{} of OpenRouter credit left" => "OpenRouter 크레딧 {} 남음",
        "Out of credit" => "크레딧 소진",
        "Key refused" => "키 거부됨",
        "OpenRouter credit" => "OpenRouter 크레딧",
        "Add credits" => "크레딧 충전",
        "Show the money left in the agent panel" => "에이전트 패널에 남은 금액 표시",
        "Off, the panel shows what the key spent today." => {
            "끄면 패널에 이 키가 오늘 쓴 금액이 표시됩니다."
        }
        "Asking OpenRouter." => "OpenRouter에 확인하고 있습니다.",
        "Available: the agent can use this key." => "사용 가능: 에이전트가 이 키를 쓸 수 있습니다.",
        "OpenRouter does not tell this key how much money is left. Set a spending limit on the key to see what is left of it." => {
            "OpenRouter가 이 키에는 남은 금액을 알려 주지 않습니다. 키에 지출 한도를 정하면 남은 한도가 표시됩니다."
        }
        "Add credits on OpenRouter, or raise the key’s limit." => {
            "OpenRouter에서 크레딧을 충전하거나 키의 한도를 올리세요."
        }
        "OpenRouter does not take this key. Paste a new one above." => {
            "OpenRouter가 이 키를 받지 않습니다. 위에 새 키를 붙여 넣으세요."
        }
        "Not known" => "알 수 없음",
        "OpenRouter could not be reached." => "OpenRouter에 연결하지 못했습니다.",
        "{} shown" => "{}개 표시",
        "Use “{}” as the model id" => "모델 ID로 “{}” 사용",
        "This model does not read images, and the agent sends it a screenshot every step." => {
            "이 모델은 이미지를 읽지 못하는데 에이전트는 단계마다 스크린샷을 보냅니다."
        }
        "Not in OpenRouter's list as loaded, so nothing is known about it. It is passed to OpenRouter as typed." => {
            "불러온 OpenRouter 목록에 없어서 알려진 정보가 없습니다. 입력한 그대로 OpenRouter에 전달됩니다."
        }
        "Reads" => "입력 형식",
        "Writes" => "출력 형식",
        "Context" => "컨텍스트",
        "Max output" => "최대 출력",
        "Reasoning" => "추론",
        "Tools" => "도구",
        "JSON output" => "JSON 출력",
        "Price" => "가격",
        "yes" => "예",
        "no" => "아니요",
        "unknown" => "알 수 없음",
        "free" => "무료",
        "varies" => "변동",
        "{} tokens" => "{} 토큰",
        "Above {} prompt tokens" => "프롬프트 {} 토큰 초과",
        "Input" => "입력",
        "Output" => "출력",
        "Cache read" => "캐시 읽기",
        "Cache write" => "캐시 쓰기",
        "Cache write (1 h)" => "캐시 쓰기(1시간)",
        "Audio input" => "오디오 입력",
        "Audio cache" => "오디오 캐시",
        "Audio output" => "오디오 출력",
        "Image input" => "이미지 입력",
        "Image output" => "이미지 출력",
        "Web search" => "웹 검색",
        "Request" => "요청",
        // The card of a question for a detail of the person's.
        "Your answer" => "답변을 입력하세요",
        "Or type your answer" => "또는 답변을 직접 입력하세요",
        "A question for you" => "질문이 있습니다",
        "The run waits" => "실행 대기 중",
        "Skipped: the field is left for you on the page." => {
            "건너뜀: 페이지의 입력란은 직접 채우도록 남겨 두었습니다."
        }
        "Keep private" => "비공개로 보관",
        "Kept in your vault as a private detail: the agent types it without ever reading it." => {
            "비공개 정보로 보관함에 저장합니다. 에이전트는 내용을 읽지 않고 그대로 입력합니다."
        }
        "Skip" => "건너뛰기",
        "Your answer is kept in your vault, so you are not asked again." => {
            "답변은 보관함에 저장되므로 다시 묻지 않습니다."
        }
        "Your answer is kept in your vault, and the task goes on with it." => {
            "답변은 보관함에 저장되며, 작업은 이 답변으로 계속됩니다."
        }
        "It could not be kept privately. Untick Keep private, or fill it in on the page yourself." => {
            "비공개로 보관할 수 없습니다. ‘비공개로 보관’ 선택을 해제하거나, 페이지에서 직접 입력하세요."
        }
        "Kept privately in your vault as {}." => "보관함에 ‘{}’ 항목으로 비공개 저장했습니다.",
        "Kept in your vault as {}." => "보관함에 ‘{}’ 항목으로 저장했습니다.",
        "Sent to the run. It could not be kept in your vault." => {
            "실행에 전달했습니다. 보관함에는 저장하지 못했습니다."
        }
        "{}: given privately" => "{}: 비공개로 제공",
        // The answers a run offers to keep, and the yes or no it stopped on.
        "1 answer" => "답변 1개",
        "{} answers" => "답변 {}개",
        "I can keep {} from this run for next time. Nothing is saved unless you say so." => {
            "이번 실행에서 나온 {}를 다음을 위해 보관할 수 있습니다. 사용자가 허락하지 않으면 아무것도 저장되지 않습니다."
        }
        "Saved to your answers" => "내 답변에 저장했습니다",
        "Skipped" => "건너뜀",
        "Yes" => "예",
        "No" => "아니요",
        "Your answer is kept in your answers for next time." => {
            "이 답변은 다음에 쓸 수 있도록 내 답변에 저장됩니다."
        }
        "Saved to your answers: {} — {}" => "내 답변에 저장했습니다: {} — {}",
        // The answer a web search drafted while the run checks it.
        "Writing the answer…" => "답변을 작성하는 중…",
        "Checking it on the page…" => "페이지에서 확인하는 중…",
        "Checked on the page" => "페이지에서 확인함",
        "Not confirmed on the page: the answer below is the page's." => {
            "페이지에서 확인되지 않음: 아래 답변은 페이지의 내용입니다."
        }
        "Not confirmed on the page." => "페이지에서 확인되지 않았습니다.",
        // What stands in the chat when there is no model key.
        "Your model key is in" => "모델 키가 등록되었습니다",
        "Add a model key to start" => "시작하려면 모델 키를 추가하세요",
        "Sid runs on your OpenRouter or OpenAI key, or on your Claude or ChatGPT plan." => {
            "Sid는 사용자의 OpenRouter 또는 OpenAI 키, 또는 Claude나 ChatGPT 요금제로 작동합니다."
        }
        "Waiting:" => "대기 중:",
        "Where keys come from" => "키는 어디서 받나요",
        "Start the task" => "작업 시작",
        "Add a key…" => "키 추가…",
        // What the chat says of a run.
        "Looking at the current tab" => "현재 탭을 보는 중",
        "Reading {} tab given as reference" => "참고용으로 받은 탭 {}개를 읽는 중",
        "Reading {} tabs given as reference" => "참고용으로 받은 탭 {}개를 읽는 중",
        "Enter this private value on the page itself, then choose Continue." => {
            "이 비공개 정보는 페이지에 직접 입력한 뒤 계속을 눌러 주세요."
        }
        "Use the approval buttons to answer Sid’s request." => {
            "Sid의 요청에는 승인 버튼으로 답해 주세요."
        }
        "Sid’s connection to the task closed." => "작업과의 연결이 끊어졌습니다.",
        "Sid is still working. Answer once the task waits for you." => {
            "Sid가 아직 작업 중입니다. 작업이 답을 기다릴 때 답해 주세요."
        }
        "That mission is no longer open." => "그 미션은 더 이상 열려 있지 않습니다.",
        "Sid hit a bug and stopped this task." => "Sid에서 오류가 발생해 이 작업을 중지했습니다.",
        "Stopped." => "중지했습니다.",
        "Stopped because the active tab changed." => "활성 탭이 바뀌어서 중지했습니다.",
        "Stopped because its tab closed." => "탭이 닫혀서 중지했습니다.",
        "Opened" => "열림",
        "Running" => "실행 중",
        "Succeeded" => "성공",
        "Failed" => "실패",
        "Rewrite the selection" => "선택한 내용 다시 쓰기",
        "Finish or stop the active run before using a shortcut." => {
            "단축 기능을 쓰기 전에 진행 중인 실행을 끝내거나 중지하세요."
        }
        "Reading your selection" => "선택한 내용을 읽는 중",
        "Done." => "완료했습니다.",
        "Sid could not continue." => "Sid가 계속할 수 없습니다.",
        // What an answer says of itself at a run's end.
        "Sid could not check this result against your request." => {
            "Sid가 이 결과를 요청과 대조해 확인하지 못했습니다."
        }
        "Sid could not confirm this: {}" => "Sid가 확인하지 못한 항목: {}",
        "Sid could not confirm these:\n{}" => "Sid가 확인하지 못한 항목:\n{}",
        "The time for this task is up, so Sid stopped here. Ask Sid to go on for the rest." => {
            "이 작업에 정해진 시간이 다 되어 여기서 멈췄습니다. 나머지를 이어가려면 Sid에게 계속하라고 요청하세요."
        }
        "This task took too many steps, so Sid stopped here. Ask Sid to go on for the rest." => {
            "이 작업의 단계 수가 한도에 이르러 여기서 멈췄습니다. 나머지를 이어가려면 Sid에게 계속하라고 요청하세요."
        }
        "Could not start the agent: {}" => "에이전트를 시작할 수 없습니다: {}",
        "Could not save the task: {}" => "작업을 저장할 수 없습니다: {}",
        "The draft could not be checked: {}" => "초안을 확인할 수 없습니다: {}",
        "The page of the draft could not be opened: {}" => "초안의 페이지를 열 수 없습니다: {}",
        "Could not open {}: {}" => "{}을(를) 열 수 없습니다: {}",
        "Choosing how to do this took too long, so I am opening the page." => {
            "방법을 정하는 데 너무 오래 걸려서 페이지를 엽니다."
        }
        "{} earlier turns" => "이전 대화 {}턴",
        "Summarized the earlier conversation so I keep track of it" => {
            "이전 대화를 요약해서 흐름을 놓치지 않도록 했습니다"
        }
        "Writing a reply" => "답변을 작성하는 중",
        "Drawing the picture" => "그림을 그리는 중",
        "No picture was drawn: no model for pictures is chosen. Choose one in Settings > Agent > Pictures. On a Claude or ChatGPT plan, pictures are drawn with an OpenRouter or OpenAI key kept beside it." => {
            "그림을 그리지 않았습니다. 그림 모델이 선택되지 않았습니다. 설정 > 에이전트 > 그림에서 고르세요. Claude나 ChatGPT 요금제를 쓰는 경우, 그림은 함께 보관된 OpenRouter 또는 OpenAI 키로 그립니다."
        }
        "The answer could not be written: {}" => "답변을 작성할 수 없습니다: {}",
        "Sid could not locate the Downloads folder." => "Sid가 다운로드 폴더를 찾을 수 없습니다.",
        "The picture could not be made: {}" => "그림을 만들 수 없습니다: {}",
        "The picture is saved as {}." => "그림을 다음 경로에 저장했습니다: {}",
        "Drawn from: {}" => "다음 설명으로 그렸습니다: {}",
        "The request could not be understood: the reading stopped" => {
            "요청을 이해할 수 없습니다: 읽기가 중단되었습니다"
        }
        "The request could not be understood: {}" => "요청을 이해할 수 없습니다: {}",
        "Understood." => "이해했습니다.",
        "Starting at {}" => "시작 위치: {}",
        "Done when {}" => "완료 조건: {}",
        "Opening the page the web search found" => "웹 검색에서 찾은 페이지를 여는 중",
        "Searched the web: nothing found" => "웹 검색: 결과 없음",
        "Searched the web: {} pages" => "웹 검색: 페이지 {}개",
        "Remembered: {} on {} is allowed from now on." => {
            "기억했습니다. 앞으로 {1}에서 ‘{0}’ 작업을 허용합니다."
        }
        "Sending or submitting" => "전송 또는 제출",
        "Posting" => "게시",
        "Creating an account" => "계정 만들기",
        "Agreeing, certifying or signing for you" => "대신 동의, 인증 또는 서명",
        "Paying" => "결제",
        "Deleting" => "삭제",
        // What the run does on the page.
        "Opening a page" => "페이지를 여는 중",
        "Going back" => "뒤로 가는 중",
        "Going forward" => "앞으로 가는 중",
        "Reloading" => "새로고침하는 중",
        "Stopping" => "로딩을 멈추는 중",
        "Finding in the page" => "페이지에서 찾는 중",
        "Using the signed-in session" => "로그인된 세션을 사용하는 중",
        "Scrolling" => "스크롤하는 중",
        "Typing into the page" => "페이지에 입력하는 중",
        "Filling in the form" => "양식을 채우는 중",
        "Using the keyboard" => "키보드를 사용하는 중",
        "Waiting for the page" => "페이지를 기다리는 중",
        "Opening search results" => "검색 결과를 여는 중",
        "Reading the page" => "페이지를 읽는 중",
        "Choosing an option" => "옵션을 선택하는 중",
        "Attaching a file" => "파일을 첨부하는 중",
        "Keeping a picture of the page" => "페이지 화면을 저장하는 중",
        "Downloading a file" => "파일을 내려받는 중",
        "Dragging" => "드래그하는 중",
        "Moving the pointer" => "포인터를 이동하는 중",
        "Interacting with the page" => "페이지와 상호작용하는 중",
        "Waiting for the page to load" => "페이지가 로드되기를 기다리는 중",
        "Nothing has happened in this task for {} minutes." => {
            "이 작업이 {}분째 진행되지 않고 있습니다."
        }
        "A page or the model has stopped answering. You can stop the task and start it again, or keep waiting." => {
            "페이지나 모델이 응답하지 않습니다. 작업을 멈추고 다시 시작하거나 계속 기다릴 수 있습니다."
        }
        "The browser could not open the page ({})." => "브라우저가 페이지를 열 수 없습니다({}).",
        "Timed out waiting for a readable page. {}" => {
            "읽을 수 있는 페이지를 기다리다 시간이 초과되었습니다. {}"
        }
        "The page navigated during the survey." => "훑어보는 동안 페이지가 이동했습니다.",
        "Waiting for the browser to commit the navigation." => {
            "브라우저가 페이지 이동을 확정하기를 기다리는 중입니다."
        }
        "Sid needs a regular web page to continue." => "계속하려면 일반 웹 페이지가 필요합니다.",
        "The page is still loading." => "페이지를 아직 로드하는 중입니다.",
        "The browser reported an empty viewport." => "브라우저가 빈 뷰포트를 보고했습니다.",
        "The page changed during observation." => "관찰하는 동안 페이지가 바뀌었습니다.",
        // A model that is slow to answer or does not: the panel's header while it is waited for, the line that says it
        // failed, and what the person is told when the run ends on it.
        "Waiting for {} · {} s" => "{} 모델 응답 대기 중 · {}초",
        "{} did not answer in time." => "{} 모델이 제때 응답하지 않았습니다.",
        "{} could not be reached. Check the network." => {
            "{} 모델에 연결할 수 없습니다. 네트워크를 확인하세요."
        }
        "The provider of {} asked Sid to slow down." => {
            "{} 모델의 제공자가 요청 속도를 늦춰 달라고 했습니다."
        }
        "The provider of {} failed on its side." => "{} 모델의 제공자 쪽에서 오류가 발생했습니다.",
        "The conversation is too long for {}." => "대화가 {} 모델이 처리하기에 너무 깁니다.",
        "{} could not answer: {}" => "{} 모델이 응답할 수 없습니다: {}",
        "The model did not answer in time, so the run stopped. The page is as the run left it: ask again to go on, or choose another model in Settings." => {
            "모델이 제때 응답하지 않아 실행이 중지되었습니다. 페이지는 실행이 남긴 상태 그대로입니다. 다시 요청하면 이어서 진행하고, 설정에서 다른 모델을 고를 수도 있습니다."
        }
        "The model could not be reached, so the run stopped. Check the network, then ask again to go on." => {
            "모델에 연결할 수 없어 실행이 중지되었습니다. 네트워크를 확인한 뒤 다시 요청하면 이어서 진행합니다."
        }
        "The model's provider is limiting requests, so the run stopped. Wait a little, then ask again to go on." => {
            "모델 제공자가 요청을 제한하고 있어 실행이 중지되었습니다. 잠시 기다린 뒤 다시 요청하면 이어서 진행합니다."
        }
        // The model list of a plan: its efforts, and what it runs.
        "Thinking effort" => "추론 강도",
        "The agent's models run on your {} plan. Your {} key, {}, checks the screen, and runs everything when you stop using the plan." => {
            "에이전트의 모델은 {} 플랜으로 실행됩니다. {} 키({})는 화면을 확인하는 데 쓰이고, 플랜 사용을 멈추면 모든 호출에 쓰입니다."
        }
        "How much the model thinks before each step. More is slower and uses more of your plan." => {
            "각 단계 전에 모델이 얼마나 깊이 생각할지 정합니다. 높을수록 느리고 플랜 사용량이 늘어납니다."
        }
        "Low" => "낮음",
        "Medium" => "보통",
        "High" => "높음",
        "Extra high" => "매우 높음",
        "Max" => "최대",
        "Runs on your {} plan: no price per token." => {
            "{} 플랜으로 실행됩니다. 토큰당 요금이 없습니다."
        }
        "Your {} plan runs {} until you pick one of its models above." => {
            "{} 플랜은 위에서 모델을 고르기 전까지 {} 모델을 사용합니다."
        }
        "Your {} plan runs the model {} is set to until you pick one of its models above." => {
            "{} 플랜은 위에서 모델을 고르기 전까지 {}에 설정된 모델을 사용합니다."
        }
        "The model's answer could not be read, so the run stopped. Ask again to go on, or choose another model in Settings." => {
            "모델의 응답을 읽을 수 없어 실행이 중지되었습니다. 다시 요청하면 이어서 진행하고, 설정에서 다른 모델을 고를 수도 있습니다."
        }
        // Said into the panel by code outside it (the windows' own stops, the tabs it is given,
        // the title of a picture it is asked to describe).
        "Describe image" => "이미지 설명",
        "Stopped when leaving the browser." => "브라우저를 떠나서 중지했습니다.",
        "Stopped: AI features are off for this profile." => {
            "중지됨: 이 프로필에서는 AI 기능이 꺼져 있습니다."
        }
        "None of those tabs has a loaded web page to read." => {
            "읽을 수 있는 웹 페이지가 로드된 탭이 없습니다."
        }
        "The tabs could not be read." => "탭을 읽을 수 없습니다.",
        "{} tab will be given to the agent with your next request." => {
            "탭 {}개를 다음 요청과 함께 에이전트에게 전달합니다."
        }
        "{} tabs will be given to the agent with your next request." => {
            "탭 {}개를 다음 요청과 함께 에이전트에게 전달합니다."
        }
        _ => return None,
    })
}
