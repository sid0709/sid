//! Korean for the files of a chat: what stands on their cards (`sidebar/files/says.rs`), and what each kind of file is
//! called, which the harness names (`sid_harness::work::kind`).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Add files" => "파일 추가",
        "Take it back" => "빼기",
        "Pasted picture" => "붙여넣은 이미지",
        "Save to Downloads" => "다운로드에 저장",
        "Saved to Downloads" => "다운로드에 저장됨",
        "This file is no longer there" => "파일을 찾을 수 없습니다",
        "It could not be saved" => "저장하지 못했습니다",
        "Zoom in" => "확대",
        "Zoom out" => "축소",
        "Show all of it" => "전체 보기",
        "This picture cannot be shown" => "이 이미지를 표시할 수 없습니다",
        "It could not be opened" => "열지 못했습니다",
        "“{}” is no longer there." => "“{}” 파일을 찾을 수 없습니다.",
        "“{}” is a folder. Add the files in it." => {
            "“{}” 항목은 폴더입니다. 안에 있는 파일을 추가하세요."
        }
        "“{}” cannot be read." => "“{}” 파일을 읽을 수 없습니다.",
        "“{}” could not be copied for Sid. Is the disk full?" => {
            "“{}” 파일을 Sid로 복사하지 못했습니다. 디스크가 가득 찼나요?"
        }
        _ => return kind(english),
    })
}

/// What a kind of file is called. One whose name is the same in both languages is not here.
fn kind(english: &str) -> Option<&'static str> {
    Some(match english {
        "text" => "텍스트",
        "web page" => "웹 페이지",
        "empty file" => "빈 파일",
        "file of an unknown kind" => "알 수 없는 종류의 파일",
        "PNG picture" => "PNG 이미지",
        "JPEG picture" => "JPEG 이미지",
        "GIF picture" => "GIF 이미지",
        "BMP picture" => "BMP 이미지",
        "TIFF picture" => "TIFF 이미지",
        "WebP picture" => "WebP 이미지",
        "HEIC picture" => "HEIC 이미지",
        "AVIF picture" => "AVIF 이미지",
        "SVG drawing" => "SVG 그림",
        "MP3 sound" => "MP3 오디오",
        "Ogg sound" => "Ogg 오디오",
        "FLAC sound" => "FLAC 오디오",
        "WAV sound" => "WAV 오디오",
        "M4A sound" => "M4A 오디오",
        "WebM video" => "WebM 동영상",
        "AVI video" => "AVI 동영상",
        "QuickTime video" => "QuickTime 동영상",
        "MP4 video" => "MP4 동영상",
        "zip archive" => "ZIP 압축 파일",
        "gzip archive" => "gzip 압축 파일",
        "7-Zip archive" => "7-Zip 압축 파일",
        "RAR archive" => "RAR 압축 파일",
        "tar archive" => "tar 묶음 파일",
        "Word document" => "Word 문서",
        "old Word document" => "이전 형식의 Word 문서",
        "RTF document" => "RTF 문서",
        "OpenDocument text" => "OpenDocument 문서",
        "Excel file" => "Excel 파일",
        "old Excel file" => "이전 형식의 Excel 파일",
        "OpenDocument sheet" => "OpenDocument 스프레드시트",
        "PowerPoint file" => "PowerPoint 파일",
        "old PowerPoint file" => "이전 형식의 PowerPoint 파일",
        "OpenDocument slides" => "OpenDocument 프레젠테이션",
        "e-book" => "전자책",
        "CSV table" => "CSV 표",
        "TSV table" => "TSV 표",
        "Markdown text" => "Markdown 문서",
        "JSON data" => "JSON 데이터",
        "XML data" => "XML 데이터",
        "YAML data" => "YAML 데이터",
        "Python program" => "Python 프로그램",
        "JavaScript program" => "JavaScript 프로그램",
        "style sheet" => "스타일 시트",
        "calendar file" => "캘린더 파일",
        "contact card" => "연락처 카드",
        "e-mail" => "이메일",
        _ => return None,
    })
}
