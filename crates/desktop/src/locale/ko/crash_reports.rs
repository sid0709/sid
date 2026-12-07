pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Crash reports" => "충돌 보고서",
        "Choose whether Sid may upload a report after a crash. Dumps from sessions with private browsing stay on this device." => {
            "Sid가 충돌 후 보고서를 업로드할 수 있는지 선택합니다. 시크릿 브라우징 세션의 덤프는 이 기기에 남습니다."
        }
        "Ask first" => "보내기 전에 묻기",
        "Always send" => "항상 보내기",
        "Never send" => "보내지 않기",
        "What is sent" => "전송되는 정보",
        "A report includes a minidump, product version, and system information. The minidump may contain page addresses, text, or other fragments of memory." => {
            "보고서에는 미니덤프, 제품 버전 및 시스템 정보가 포함됩니다. 미니덤프에는 페이지 주소, 텍스트 또는 기타 메모리 일부가 포함될 수 있습니다."
        }
        "Pending crash reports" => "대기 중인 충돌 보고서",
        "No crash reports are waiting to be sent." => "전송 대기 중인 충돌 보고서가 없습니다.",
        "Sending a crash report…" => "충돌 보고서 보내는 중…",
        "Send pending reports" => "대기 중인 보고서 보내기",
        "Crash report" => "충돌 보고서",
        "{} · {} KB" => "{} · {}KB",
        "Crash report ingest key" => "충돌 보고서 접수 키",
        "Crash report server" => "충돌 보고서 서버",
        "Advanced. Leave the key blank to keep the current key." => {
            "고급 설정입니다. 기존 키를 유지하려면 키를 비워 두세요."
        }
        "Sid quit unexpectedly. Send a crash report?" => {
            "Sid가 예기치 않게 종료되었습니다. 충돌 보고서를 보내시겠습니까?"
        }
        "Send once" => "한 번 보내기",
        "Don’t send" => "이번에 보내지 않기",
        "Could not save crash report settings." => "충돌 보고서 설정을 저장할 수 없습니다.",
        "Set up a crash report server and allow reporting first." => {
            "먼저 충돌 보고서 서버를 설정하고 보고를 허용하세요."
        }
        "Enter an HTTPS crash report server address." => {
            "HTTPS 충돌 보고서 서버 주소를 입력하세요."
        }
        "Enter a valid crash report ingest key." => "유효한 충돌 보고서 접수 키를 입력하세요.",
        "Could not store the crash report key securely." => {
            "충돌 보고서 키를 안전하게 저장할 수 없습니다."
        }
        "Wait for the current crash report upload to finish." => {
            "충돌 보고서 업로드가 끝날 때까지 기다려 주세요."
        }
        "Could not delete the local crash report." => "이 기기의 충돌 보고서를 삭제할 수 없습니다.",
        "The crash report was sent, but Sid could not remove the local copy." => {
            "충돌 보고서를 보냈지만 이 기기의 사본을 삭제할 수 없습니다."
        }
        "Could not send the crash report. Sid will try again later." => {
            "충돌 보고서를 보낼 수 없습니다. 나중에 다시 시도합니다."
        }
        "Set a crash report ingest key in Settings." => {
            "설정에서 충돌 보고서 접수 키를 지정하세요."
        }
        "Sid could not read the local crash report." => "이 기기의 충돌 보고서를 읽을 수 없습니다.",
        "The crash report server did not accept the report." => {
            "충돌 보고서 서버가 보고서를 접수하지 않았습니다."
        }
        _ => return None,
    })
}
