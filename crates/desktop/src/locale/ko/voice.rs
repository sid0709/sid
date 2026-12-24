pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Start voice input" => "음성 입력 시작",
        "Stop voice input" => "음성 입력 중지",
        "Getting the microphone ready…" => "마이크 준비 중…",
        "Listening…" => "듣는 중…",
        "Finishing voice input…" => "음성 입력 마무리 중…",
        "Voice input is unavailable for this language or device." => {
            "이 언어 또는 기기에서는 음성 입력을 사용할 수 없습니다."
        }
        "Microsoft processes the audio from your microphone to turn it into text. You are asked this once." => {
            "Microsoft가 마이크로 입력된 소리를 처리하여 텍스트로 변환합니다. 이 질문은 한 번만 합니다."
        }
        "On-device recognition is unavailable. Apple processes the audio from your microphone to turn it into text. You are asked this once." => {
            "기기에서 음성을 인식할 수 없습니다. Apple이 마이크로 입력된 소리를 처리하여 텍스트로 변환합니다. 이 질문은 한 번만 합니다."
        }
        "Turn on Online speech recognition in Windows Settings, then try again." => {
            "Windows 설정에서 온라인 음성 인식을 켠 뒤 다시 시도하세요."
        }
        "Windows has no speech recognition for this language. Add its speech pack in Settings > Time & language > Language & region." => {
            "Windows에 이 언어의 음성 인식이 없습니다. 설정 > 시간 및 언어 > 언어 및 지역에서 음성 팩을 추가하세요."
        }
        "Use online voice input?" => "온라인 음성 입력을 사용할까요?",
        "Start recording" => "녹음 시작",
        "Could not start voice input. Try again." => {
            "음성 입력을 시작할 수 없습니다. 다시 시도하세요."
        }
        "Allow microphone and speech access in system settings." => {
            "시스템 설정에서 마이크와 음성 인식 접근을 허용하세요."
        }
        "Let Sid in as the card under System Settings shows, then try again." => {
            "시스템 설정 아래 카드의 안내대로 Sid를 허용한 뒤 다시 시도하세요."
        }
        "Voice input stopped. Try again." => "음성 입력이 중단되었습니다. 다시 시도하세요.",
        "Voice input needs Dictation: turn it on in System Settings > Keyboard > Dictation, then try again." => {
            "음성 입력에는 받아쓰기가 필요합니다. 시스템 설정 > 키보드 > 받아쓰기를 켠 뒤 다시 시도하세요."
        }
        _ => return None,
    })
}
