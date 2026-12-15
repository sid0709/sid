//! Korean for the box that asks Sid from any app, and its keys in Settings.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Ask Sid from any app" => "다른 앱에서 Sid에게 묻기",
        "Press these keys in any app to open a small box, ask a question and read the answer there. It runs in the agent panel of your Sid window, which stays behind." => {
            "어떤 앱에서든 이 키를 누르면 작은 창이 열려 질문하고 그 자리에서 답을 볼 수 있습니다. 질문은 뒤에 머무는 Sid 창의 에이전트 패널에서 실행됩니다."
        }
        "⌥⇧Space" => "⌥⇧Space",
        "⌥Space" => "⌥Space",
        "⇧⌘Space" => "⇧⌘Space",
        "These keys are taken" => "이 키는 이미 사용 중입니다",
        "Another app uses {}. Choose other keys in Settings > Accessibility." => {
            "다른 앱이 {}을(를) 사용하고 있습니다. 설정 > 손쉬운 사용에서 다른 키를 고르세요."
        }
        "Ask Sid anything" => "Sid에게 무엇이든 물어보세요",
        "Open a Sid window that uses the agent, then ask again." => {
            "에이전트를 쓰는 Sid 창을 연 뒤 다시 물어보세요."
        }
        "The question runs in the agent panel of your Sid window, which stays where it is. The answer shows here." => {
            "질문은 Sid 창의 에이전트 패널에서 실행되며, 그 창은 그대로 둡니다. 답은 여기에 표시됩니다."
        }
        "Open in Sid" => "Sid에서 열기",
        "Sid is working…" => "Sid가 작업 중…",
        "Sid needs your answer in its panel." => "Sid가 패널에서 답을 기다리고 있습니다.",
        "Sid stopped without an answer." => "Sid가 답 없이 멈췄습니다.",
        "Summarize the page open in Sid" => "Sid에 열린 페이지 요약하기",
        "List the key points as bullets" => "핵심을 목록으로 정리하기",
        "Explain this page simply" => "이 페이지를 쉽게 설명하기",
        "Try asking" => "이렇게 물어보세요",
        "Asks Sid about" => "Sid에게 묻는 페이지",
        "No Sid window can take questions" => "질문을 받을 Sid 창이 없습니다",
        "Sid's answer" => "Sid의 답",
        _ => return None,
    })
}
