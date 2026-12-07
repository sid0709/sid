import Foundation

// The words of the app are looked up by the Android key names. The tables in `Resources/{en,ko}.lproj` are made
// by `tools/sync_strings.py` from the Android resources and `tools/strings/*.json`, so both apps say the same.
// Always go through these functions (`Text(t("address_hint"))`), never a literal.

/// A string without arguments.
func t(_ key: String) -> String {
    NSLocalizedString(key, comment: "")
}

/// A string with `%1$@` (text) and `%1$lld` (whole number: pass an `Int`) placeholders.
func t(_ key: String, _ arguments: CVarArg...) -> String {
    String(format: NSLocalizedString(key, comment: ""), locale: Locale.current, arguments: arguments)
}

/// A string whose wording depends on a number (`Localizable.stringsdict`). Pass all the arguments the string
/// takes, in order; the number is the one the string's rule is on (the last one, see sync_strings.py), as an `Int`.
func tplural(_ key: String, _ arguments: CVarArg...) -> String {
    String(format: NSLocalizedString(key, comment: ""), locale: Locale.current, arguments: arguments)
}
