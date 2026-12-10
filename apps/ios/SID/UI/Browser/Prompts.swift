import SwiftUI

/// The questions that wait for an answer, drawn as the design's confirm sheet (`confirmSheet`): a site's permission
/// request, a risky download, a bookmarks file another app handed over, and the menu of a link. Put it at the root of the
/// screen, over everything; each question is a sheet while the store holds it.
struct BrowserPrompts: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        ZStack {
            if let ask = store.permissionAsk {
                PermissionPromptSheet(ask: ask).id(ask.id)
            }
            if let pending = store.pendingDownload {
                DownloadWarningSheet(pending: pending).id(pending.id)
            }
            if let pending = store.pendingImport {
                ImportBookmarksSheet(pending: pending).id(pending.id)
            }
            if let target = store.linkTarget {
                LinkSheet(target: target, onDismiss: { store.linkTarget = nil }).id(target.id)
            }
        }
    }
}

/// The design's confirm sheet: a title, the words in `message`, then the button that does it and one that does not.
/// Closing the sheet any other way (scrim, a drag) calls `onDismiss`. Whichever button is pressed, the sheet slides away
/// first and then its callback runs. `danger` draws the first button in the warning colour.
struct PromptConfirmSheet<Message: View>: View {
    let title: String
    let okLabel: String
    let onOk: () -> Void
    let noLabel: String
    let onNo: () -> Void
    let onDismiss: () -> Void
    let danger: Bool
    let message: Message

    init(
        title: String, okLabel: String, onOk: @escaping () -> Void, noLabel: String, onNo: @escaping () -> Void,
        onDismiss: @escaping () -> Void, danger: Bool = false, @ViewBuilder message: () -> Message
    ) {
        self.title = title
        self.okLabel = okLabel
        self.onOk = onOk
        self.noLabel = noLabel
        self.onNo = onNo
        self.onDismiss = onDismiss
        self.danger = danger
        self.message = message()
    }

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: title) {
            ConfirmBody(title: title, okLabel: okLabel, onOk: onOk, noLabel: noLabel, onNo: onNo, danger: danger) { message }
        }
    }
}

private struct ConfirmBody<Message: View>: View {
    @Environment(\.sheetDismiss) private var dismiss
    let title: String
    let okLabel: String
    let onOk: () -> Void
    let noLabel: String
    let onNo: () -> Void
    let danger: Bool
    @ViewBuilder let message: () -> Message

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SheetText(title, size: 20, weight: 700, spacing: -0.02)
                .accessibilityAddTraits(.isHeader)
            VStack(alignment: .leading, spacing: 0) { message() }
                .padding(.top, 6)
        }
        .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
        .frame(maxWidth: .infinity, alignment: .leading)
        VStack(spacing: 10) {
            SheetButton(okLabel, kind: danger ? .danger : .primary) { dismiss(then: onOk) }
            SheetButton(noLabel) { dismiss(then: onNo) }
        }
        .padding(.top, 16)
    }
}

/// The words of a confirm sheet: muted, with the design's loose line spacing.
private struct ConfirmText: View {
    @Environment(\.sid) private var sid
    let text: String
    var danger = false

    var body: some View {
        SheetText(text, size: 14, color: danger ? sid.danger : sid.muted, lineHeight: 1.55)
    }
}

// MARK: - permission

/// "example.org wants to use your camera": Allow or Block, and, when the answer can be kept (never in a private tab), a
/// switch to keep it for the site. Closing the sheet any other way counts as Block, not remembered.
struct PermissionPromptSheet: View {
    @EnvironmentObject private var store: BrowserStore
    let ask: PermissionAsk
    @State private var rememberChoice = false

    var body: some View {
        let keep = ask.canRemember && rememberChoice
        PromptConfirmSheet(
            title: t("prompt_permission_title"),
            okLabel: t("common_allow"),
            onOk: { store.answer(ask, allow: true, remember: keep) },
            noLabel: t("common_block"),
            onNo: { store.answer(ask, allow: false, remember: keep) },
            onDismiss: { store.answer(ask, allow: false, remember: false) }
        ) {
            ConfirmText(text: message)
            if ask.canRemember {
                SheetList {
                    SheetSwitchRow(t("prompt_permission_remember"), checked: rememberChoice) { rememberChoice.toggle() }
                }
                .padding(.top, 14)
            }
        }
    }

    /// "example.org wants to use your camera and microphone." The names are joined the way the language does it.
    private var message: String {
        let order: [MobilePermission] = [.camera, .microphone, .location]
        let names = order.filter { ask.permissions.contains($0) }.map { permission -> String in
            switch permission {
            case .camera: return t("prompt_permission_camera")
            case .microphone: return t("prompt_permission_microphone")
            case .location: return t("prompt_permission_location")
            }
        }
        switch names.count {
        case 0: return t("prompt_permission_generic", ask.host)
        case 1: return t("prompt_permission_message", ask.host, names[0])
        case 2: return t("prompt_permission_message", ask.host, t("prompt_list_two", names[0], names[1]))
        default: return t("prompt_permission_message", ask.host, t("prompt_list_three", names[0], names[1], names[2]))
        }
    }
}

// MARK: - download and import

/// Asks before a download that desktop browsers also ask about. A dangerous file draws the Download button in the warning
/// colour and the warning in it too.
struct DownloadWarningSheet: View {
    @EnvironmentObject private var store: BrowserStore
    let pending: PendingDownload

    var body: some View {
        let dangerous = pending.warning == .dangerous
        PromptConfirmSheet(
            title: t("prompt_download_title"),
            okLabel: t("prompt_download_confirm"),
            onOk: { store.answerDownload(pending, accepted: true) },
            noLabel: t("common_cancel"),
            onNo: { store.answerDownload(pending, accepted: false) },
            onDismiss: { store.dismissDownloadPrompt() },
            danger: dangerous
        ) {
            SheetText(pending.fileName, size: 14, weight: 700, lineHeight: 1.55, maxLines: 2)
            if !pending.host.isEmpty { ConfirmText(text: t("prompt_download_from", pending.host)) }
            ConfirmText(text: t(dangerous ? "prompt_download_dangerous" : "prompt_download_insecure"), danger: dangerous)
                .padding(.top, 8)
        }
    }
}

/// Asks before the bookmarks of a file another app handed over are added.
struct ImportBookmarksSheet: View {
    @EnvironmentObject private var store: BrowserStore
    let pending: PendingImport

    var body: some View {
        PromptConfirmSheet(
            title: t("browser_import_title"),
            okLabel: t("browser_import_confirm"),
            onOk: { store.confirmImport(pending) },
            noLabel: t("common_cancel"),
            onNo: { store.cancelImport(pending) },
            onDismiss: { store.cancelImport(pending) }
        ) {
            ConfirmText(text: t("browser_import_message", pending.name))
        }
    }
}
