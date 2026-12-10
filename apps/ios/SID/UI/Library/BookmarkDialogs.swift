import SwiftUI

/// What a sheet that asks for a folder's name holds: the field and the buttons.
struct BookmarkFolderNameBody: View {
    let title: String
    let confirmLabel: String
    let onConfirm: (String) -> Void
    let close: () -> Void
    @State private var name: String
    @FocusState private var focused: Bool

    init(title: String, initial: String, confirmLabel: String, onConfirm: @escaping (String) -> Void, close: @escaping () -> Void) {
        self.title = title
        self.confirmLabel = confirmLabel
        self.onConfirm = onConfirm
        self.close = close
        _name = State(initialValue: initial)
    }

    private var valid: Bool { !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        VStack(spacing: 0) {
            LibrarySheetHeading(title: title)
            LibraryPillFrame(icon: "folder") {
                LibraryTextField(placeholder: t("library_folder_name"), text: $name)
                    .focused($focused)
                    .submitLabel(.done)
                    .onSubmit { if valid { accept() } }
            }
            .padding(.top, 14)
            LibrarySheetButtons(ok: confirmLabel, onOk: accept, onCancel: close, okEnabled: valid)
        }
        .task { focused = true }
    }

    private func accept() {
        close()
        onConfirm(name.trimmingCharacters(in: .whitespacesAndNewlines))
    }
}

extension LibraryOverlays {
    /// Asks for a folder's name in this page's sheet: for a new folder (empty `initial`) and for renaming one.
    func askFolderName(title: String, initial: String, confirmLabel: String, onConfirm: @escaping (String) -> Void) {
        open(
            LibrarySheet(label: title) { close in
                AnyView(
                    BookmarkFolderNameBody(
                        title: title, initial: initial, confirmLabel: confirmLabel, onConfirm: onConfirm, close: close
                    )
                )
            }
        )
    }

    /// Confirms deleting a folder with everything in it; says how many bookmarks go with it.
    func confirmDeleteFolder(name: String, pageCount: Int, onConfirm: @escaping () -> Void) {
        let message = pageCount == 0
            ? t("library_folder_delete_empty", name)
            : tplural("library_folder_delete_message", name, pageCount)
        confirm(title: t("library_folder_delete_title"), message: message, ok: t("common_delete"), onOk: onConfirm)
    }
}
