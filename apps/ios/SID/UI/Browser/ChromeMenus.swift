import SwiftUI

// The rows of the three popovers of the bars. Each goes into `.chromePopover(isPresented:)` on the button it belongs to;
// `onDismiss` closes the popover and is called before the row's own action.

/// The address menu of a long press on the pill: copy, share (when a page is shown) and paste and go.
struct PillMenu: View {
    let hasPage: Bool
    let onDismiss: () -> Void
    let onCopy: () -> Void
    let onShare: () -> Void
    let onPaste: () -> Void

    var body: some View {
        if hasPage {
            ChromeMenuItem(t("chrome_copy_address"), icon: "copy") { onDismiss(); onCopy() }
            ChromeMenuItem(t("chrome_share"), icon: "share") { onDismiss(); onShare() }
        }
        ChromeMenuItem(t("chrome_paste_go"), icon: "link") { onDismiss(); onPaste() }
    }
}

/// The pages behind the one showing, as a popover of the back button: each row jumps there.
struct BackHistoryMenu: View {
    let stops: [HistoryStop]
    let onDismiss: () -> Void
    let onGoTo: (Int) -> Void

    var body: some View {
        ChromeMenuHeading(text: t("chrome_back_history"))
        ForEach(stops) { stop in
            ChromeMenuItem(
                stop.title, detail: stop.host,
                leading: AnyView(SiteFav(host: stop.host, label: stop.host, size: 18, radius: 6, fontSize: 10))
            ) {
                onDismiss()
                onGoTo(stop.offset)
            }
        }
    }
}

/// What a long press on the tabs button offers: a new tab, a new private tab, closing this one, bringing one back.
struct TabsMenu: View {
    let reopenable: Bool
    let onDismiss: () -> Void
    let onNewTab: () -> Void
    let onNewPrivateTab: () -> Void
    let onCloseTab: () -> Void
    let onReopenTab: () -> Void

    var body: some View {
        ChromeMenuItem(t("common_new_tab"), icon: "plus") { onDismiss(); onNewTab() }
        ChromeMenuItem(t("chrome_new_private_tab"), icon: "mask") { onDismiss(); onNewPrivateTab() }
        ChromeMenuDivider()
        ChromeMenuItem(t("chrome_close_tab"), icon: "x") { onDismiss(); onCloseTab() }
        ChromeMenuItem(t("chrome_reopen_tab"), icon: "undo", enabled: reopenable) { onDismiss(); onReopenTab() }
    }
}
