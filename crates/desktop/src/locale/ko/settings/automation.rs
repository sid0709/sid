//! Korean for the agent's automation pages and messages: scheduled tasks, recorded routines and
//! the notifications and run notes that come of them, in the words Chrome, Edge and Whale use.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    scheduled(english)
        .or_else(|| routines(english))
        .or_else(|| gestures(english))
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
