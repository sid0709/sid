//! Korean for the Media codecs page and the messages of the update check and install, in the
//! words Chrome, Edge and Whale use. Product and format names (H.264, AAC, VP9, AV1, Opus,
//! Widevine) stay as they are.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The Media codecs page, and the row that leads to it in About.
        "Media codecs" => "미디어 코덱",
        "Which audio and video formats this build of Sid can play." => {
            "이 Sid 빌드에서 재생할 수 있는 오디오 및 동영상 형식입니다."
        }
        "Check which audio and video formats this build can play, such as H.264 and AAC." => {
            "이 빌드에서 H.264, AAC 등 어떤 오디오 및 동영상 형식을 재생할 수 있는지 확인합니다."
        }
        "H.264 video" => "H.264 동영상",
        "AAC audio" => "AAC 오디오",
        "VP9 video" => "VP9 동영상",
        "AV1 video" => "AV1 동영상",
        "Opus audio" => "Opus 오디오",
        "Supported" => "지원됨",
        "Not supported by this build" => "이 빌드에서 지원되지 않음",
        "Protected video (DRM)" => "보호된 동영상(DRM)",
        "Widevine is not included in this build, so services that need it do not play." => {
            "이 빌드에는 Widevine이 포함되어 있지 않아, Widevine이 필요한 서비스는 재생되지 않습니다."
        }
        // Checking for an update and installing it go out the way the window's pages do.
        "The profile’s proxy is not connected, so nothing was sent from this computer." => {
            "프로필의 프록시가 연결되어 있지 않아 이 컴퓨터에서는 아무것도 전송되지 않았습니다."
        }
        "The profile’s proxy is not connected, so nothing was sent from this computer. Open the releases page and download the release there." => {
            "프로필의 프록시가 연결되어 있지 않아 이 컴퓨터에서는 아무것도 전송되지 않았습니다. 릴리스 페이지를 열어 그곳에서 릴리스를 다운로드하세요."
        }
        _ => return None,
    })
}
