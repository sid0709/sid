pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Also use Google Web Risk" => "Google Web Risk도 사용",
        "Google Web Risk API key" => "Google Web Risk API 키",
        "Save key and enable" => "키 저장 및 사용",
        "Turn off and remove key" => "끄고 키 삭제",
        "Google Web Risk status" => "Google Web Risk 상태",
        "Sid sends only a matching hash prefix to Google. Your key is kept in this device’s credential store. Google can miss risky sites or flag safe ones. Requests use your Google Cloud project and may incur charges." => {
            "Sid는 일치하는 해시의 앞부분만 Google에 보냅니다. 키는 이 기기의 자격 증명 저장소에 보관됩니다. Google은 위험한 사이트를 놓치거나 안전한 사이트를 위험하다고 표시할 수 있습니다. 요청에 사용되는 Google Cloud 프로젝트에 비용이 청구될 수 있습니다."
        }
        "Opening the credential store…" => "자격 증명 저장소를 여는 중…",
        "Downloading Google Web Risk lists…" => "Google Web Risk 목록을 다운로드하는 중…",
        "Google Web Risk lists are ready." => "Google Web Risk 목록을 사용할 수 있습니다.",
        "Could not access the Google Web Risk key." => "Google Web Risk 키에 접근할 수 없습니다.",
        "Google refused this key. Check the Web Risk API and key restrictions in Google Cloud." => {
            "Google이 이 키를 거부했습니다. Google Cloud에서 Web Risk API와 키 제한 설정을 확인하세요."
        }
        "Google Web Risk request limit reached. Sid will try again later." => {
            "Google Web Risk 요청 한도에 도달했습니다. Sid가 나중에 다시 시도합니다."
        }
        "Could not reach Google Web Risk. Sid will try again later." => {
            "Google Web Risk에 연결할 수 없습니다. Sid가 나중에 다시 시도합니다."
        }
        "Could not verify the Google Web Risk lists. Sid will try again later." => {
            "Google Web Risk 목록을 확인할 수 없습니다. Sid가 나중에 다시 시도합니다."
        }
        "Could not save the Google Web Risk lists on this device." => {
            "이 기기에 Google Web Risk 목록을 저장할 수 없습니다."
        }
        "Sid is opening the credential store. Try again in a moment." => {
            "Sid가 자격 증명 저장소를 여는 중입니다. 잠시 후 다시 시도하세요."
        }
        "Could not change the Google Web Risk key." => "Google Web Risk 키를 변경할 수 없습니다.",
        "Google Web Risk is enabled for this profile." => {
            "이 프로필에서 Google Web Risk가 켜졌습니다."
        }
        "Google Web Risk is off for this profile." => "이 프로필에서 Google Web Risk가 꺼졌습니다.",
        "Potentially deceptive site" => "피싱이 의심되는 사이트",
        "Potentially harmful software" => "유해한 소프트웨어가 있는 것으로 의심되는 사이트",
        "<strong>{}</strong> may try to trick you into sharing personal information or installing software." => {
            "<strong>{}</strong>에서 사용자를 속여 개인정보를 입력하게 하거나 소프트웨어를 설치하도록 유도할 수 있습니다."
        }
        "<strong>{}</strong> may contain software that can steal information or damage files." => {
            "<strong>{}</strong>에 정보를 훔치거나 파일을 손상시킬 수 있는 소프트웨어가 있을 수 있습니다."
        }
        "Advisory provided by Google" => "Google에서 제공한 경고",
        "Learn more about deceptive sites" => "피싱 사이트 자세히 알아보기",
        "Learn more about malicious software" => "멀웨어 자세히 알아보기",
        "Sid checks the public lists on this device. Sid also checks Google Web Risk for this profile if you enable it below." => {
            "Sid는 이 기기에서 공개 목록을 확인합니다. 아래에서 Google Web Risk를 켜면 이 프로필에서 해당 목록도 확인합니다."
        }
        _ => return None,
    })
}
