import XCTest
@testable import SID

/// The word tables are made by `tools/sync_strings.py`; these tests check what the app really carries.
final class StringsTests: XCTestCase {
    private func bundle(_ language: String) throws -> Bundle {
        let path = try XCTUnwrap(Bundle.main.path(forResource: language, ofType: "lproj"), "\(language).lproj is not in the app")
        return try XCTUnwrap(Bundle(path: path))
    }

    private func strings(_ language: String) throws -> [String: String] {
        let path = try XCTUnwrap(bundle(language).path(forResource: "Localizable", ofType: "strings"))
        return try XCTUnwrap(NSDictionary(contentsOfFile: path) as? [String: String])
    }

    private func plurals(_ language: String) throws -> [String: Any] {
        let path = try XCTUnwrap(bundle(language).path(forResource: "Localizable", ofType: "stringsdict"))
        return try XCTUnwrap(NSDictionary(contentsOfFile: path) as? [String: Any])
    }

    private func placeholders(_ text: String) -> [String] {
        let pattern = try! NSRegularExpression(pattern: "%(\\d+\\$)?(@|lld)")
        let range = NSRange(text.startIndex..., in: text)
        return pattern.matches(in: text, range: range).map { String(text[Range($0.range, in: text)!]) }.sorted()
    }

    func testBothLanguagesHaveTheSameKeys() throws {
        let english = try strings("en")
        let korean = try strings("ko")
        XCTAssertGreaterThan(english.count, 250)
        XCTAssertEqual(Set(english.keys), Set(korean.keys))
        XCTAssertEqual(Set(try plurals("en").keys), Set(try plurals("ko").keys))
    }

    func testNoWordIsEmptyAndThePlaceholdersAgree() throws {
        let english = try strings("en")
        let korean = try strings("ko")
        for (key, text) in english {
            XCTAssertFalse(text.isEmpty, "en \(key)")
            XCTAssertFalse(korean[key, default: ""].isEmpty, "ko \(key)")
            XCTAssertEqual(placeholders(text), placeholders(korean[key] ?? ""), "placeholders of \(key)")
        }
    }

    func testKoreanIsReallyKorean() throws {
        let ko = try bundle("ko")
        XCTAssertEqual(ko.localizedString(forKey: "common_ok", value: nil, table: nil), "확인")
        XCTAssertEqual(ko.localizedString(forKey: "menu_settings", value: nil, table: nil), "설정")
        let en = try bundle("en")
        XCTAssertEqual(en.localizedString(forKey: "common_ok", value: nil, table: nil), "OK")
    }

    func testPluralsPickTheRightWordsInBothLanguages() throws {
        let en = try bundle("en")
        let ko = try bundle("ko")
        let tabs = en.localizedString(forKey: "tabs_count", value: nil, table: nil)
        XCTAssertEqual(String(format: tabs, locale: Locale(identifier: "en"), 1), "1 tab")
        XCTAssertEqual(String(format: tabs, locale: Locale(identifier: "en"), 5), "5 tabs")
        let koreanTabs = ko.localizedString(forKey: "tabs_count", value: nil, table: nil)
        XCTAssertEqual(String(format: koreanTabs, locale: Locale(identifier: "ko"), 3), "탭 3개")
        // A plural with another argument before the number: the folder's name, then how many bookmarks.
        let delete = en.localizedString(forKey: "library_folder_delete_message", value: nil, table: nil)
        XCTAssertEqual(
            String(format: delete, locale: Locale(identifier: "en"), "Work" as NSString, 1),
            "The folder “Work” and its 1 bookmark will be deleted."
        )
        XCTAssertEqual(
            String(format: delete, locale: Locale(identifier: "en"), "Work" as NSString, 3),
            "The folder “Work” and its 3 bookmarks will be deleted."
        )
    }

    func testTheSettingsWordWithTwoReorderedArgumentsKeepsItsOrderInKorean() throws {
        let ko = try bundle("ko")
        let format = ko.localizedString(forKey: "settings_permissions_reset_description", value: nil, table: nil)
        XCTAssertEqual(String(format: format, "카메라" as NSString, "example.org" as NSString), "example.org의 카메라 권한 초기화")
    }

    func testThePermissionAndAppNamesAreLocalizedForTheSystem() throws {
        for language in ["en", "ko"] {
            let path = try XCTUnwrap(bundle(language).path(forResource: "InfoPlist", ofType: "strings"))
            let table = try XCTUnwrap(NSDictionary(contentsOfFile: path) as? [String: String])
            for key in ["CFBundleDisplayName", "NSCameraUsageDescription", "NSMicrophoneUsageDescription", "NSLocationWhenInUseUsageDescription"] {
                XCTAssertFalse(table[key, default: ""].isEmpty, "\(language) \(key)")
            }
        }
    }
}
