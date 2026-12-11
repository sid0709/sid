"""Purpose strings for Sid's main bundle: the microphone and speech recognition, and Bluetooth, which Chromium uses to
reach a phone for its passkeys (the QR code a site's sign-in shows). Without a Bluetooth string macOS would stop Sid the
moment Chromium looks for the phone."""

import plistlib


PURPOSES = {
    "en": {
        "NSMicrophoneUsageDescription": "Sid uses the microphone for voice input and when you allow a website to use it.",
        "NSSpeechRecognitionUsageDescription": "Sid uses speech recognition to turn what you say into draft text.",
        "NSBluetoothAlwaysUsageDescription": "Sid uses Bluetooth to reach your phone when you sign in to a website with a passkey on it.",
    },
    "ko": {
        "NSMicrophoneUsageDescription": "Sid는 음성 입력을 하거나 웹사이트에 마이크 사용을 허용할 때 마이크를 사용합니다.",
        "NSSpeechRecognitionUsageDescription": "Sid는 음성 인식으로 말한 내용을 초안 텍스트로 변환합니다.",
        "NSBluetoothAlwaysUsageDescription": "Sid는 휴대폰에 있는 패스키로 웹사이트에 로그인할 때 블루투스로 휴대폰에 연결합니다.",
    },
}


def install(bundle, info):
    info["CFBundleDevelopmentRegion"] = "en"
    info.update(PURPOSES["en"])
    for language, strings in PURPOSES.items():
        directory = bundle / "Contents/Resources" / f"{language}.lproj"
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "InfoPlist.strings").write_bytes(plistlib.dumps(strings, fmt=plistlib.FMT_BINARY))
