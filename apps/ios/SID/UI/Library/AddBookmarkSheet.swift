import SwiftUI

/// Saves a page as a bookmark, in a folder the person picks. When the page is bookmarked already the same sheet edits it
/// (title, address, folder) and can remove it. Put it at the root of the screen while it is up; `onDismiss` is called once
/// it has slid away.
struct AddBookmarkSheet: View {
    @EnvironmentObject private var store: BrowserStore
    let title: String
    let address: String
    let onDismiss: () -> Void

    init(title: String, address: String, onDismiss: @escaping () -> Void) {
        self.title = title
        self.address = address
        self.onDismiss = onDismiss
    }

    var body: some View {
        // What is already saved is read here, so that the form starts with it and does not jump when it appears.
        AddBookmarkForm(
            title: title,
            address: address,
            existing: store.library.findBookmark(address: address),
            folders: store.library.bookmarkFolders(),
            onDismiss: onDismiss
        )
    }
}

/// The state of the sheet, and the sheet over it that asks for the name of a new folder.
private struct AddBookmarkForm: View {
    let address: String
    let onDismiss: () -> Void

    @EnvironmentObject private var store: BrowserStore
    /// What was saved when the sheet opened. Kept as it was, so that saving a new bookmark does not turn the sheet
    /// into an edit sheet while it closes.
    @State private var existing: MobileBookmark?
    @State private var titleText: String
    @State private var addressText: String
    @State private var folder: [UInt32]
    @State private var folders: [MobileFolder]
    @State private var failed = false
    @State private var creatingFolder = false

    init(title: String, address: String, existing: MobileBookmark?, folders: [MobileFolder], onDismiss: @escaping () -> Void) {
        self.address = address
        self.onDismiss = onDismiss
        _existing = State(initialValue: existing)
        _titleText = State(initialValue: existing?.title ?? title)
        _addressText = State(initialValue: address)
        _folder = State(initialValue: existing?.place.folder ?? [])
        _folders = State(initialValue: folders)
    }

    var body: some View {
        let sheetTitle = t(existing == nil ? "library_add_bookmark" : "library_edit_bookmark")
        ZStack {
            SidSheet(onDismiss: onDismiss, label: sheetTitle) {
                AddBookmarkContent(
                    heading: sheetTitle, address: address, editing: existing != nil,
                    titleText: field($titleText), addressText: field($addressText), folder: $folder, folders: folders, failed: failed,
                    onSave: save, onRemove: remove, onNewFolder: { creatingFolder = true }
                )
            }
            if creatingFolder {
                NewFolderSheet(onConfirm: createFolder, onDismiss: { creatingFolder = false })
            }
        }
    }

    /// A text of the form: writing in it clears the note that the last save failed.
    private func field(_ text: Binding<String>) -> Binding<String> {
        Binding(get: { text.wrappedValue }, set: { text.wrappedValue = $0; failed = false })
    }

    private func fail() {
        failed = true
        AccessibilityNotification.Announcement(t("library_save_failed")).post()
    }

    private func save(_ dismiss: SheetDismiss) {
        let library = store.library
        let trimmedAddress = addressText.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedTitle = titleText.trimmingCharacters(in: .whitespacesAndNewlines)
        let newTitle = trimmedTitle.isEmpty ? trimmedAddress : trimmedTitle
        guard let existing else {
            if library.addBookmark(title: newTitle, address: address, folder: folder) {
                store.libraryChanged()
                dismiss()
            } else {
                fail()
            }
            return
        }
        // Editing keeps the place valid; only moving to another folder changes it, so that comes last.
        guard library.editBookmark(place: existing.place, title: newTitle, address: trimmedAddress) else {
            fail()
            return
        }
        let moved = folder == existing.place.folder || library.moveBookmark(place: existing.place, folder: folder)
        store.libraryChanged()
        if moved { dismiss() } else { fail() }
    }

    private func remove(_ dismiss: SheetDismiss) {
        if let existing, store.library.removeBookmark(place: existing.place) { store.libraryChanged() }
        dismiss()
    }

    /// The new folder is made inside the one that is chosen. Existing paths do not move, so the new folder is the
    /// one path that was not there before.
    private func createFolder(_ name: String) {
        creatingFolder = false
        let library = store.library
        let before = Set(folders.map(\.path))
        guard library.addBookmarkFolder(parent: folder, title: name) else {
            fail()
            return
        }
        store.libraryChanged()
        let updated = library.bookmarkFolders()
        folders = updated
        if let created = updated.first(where: { !before.contains($0.path) }) {
            folder = created.path
        }
    }
}

/// What the sheet holds: the heading, the fields, the folders, a note when the save failed, and the buttons.
private struct AddBookmarkContent: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    let heading: String
    let address: String
    let editing: Bool
    @Binding var titleText: String
    @Binding var addressText: String
    @Binding var folder: [UInt32]
    let folders: [MobileFolder]
    let failed: Bool
    let onSave: (SheetDismiss) -> Void
    let onRemove: (SheetDismiss) -> Void
    let onNewFolder: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                SheetText(heading, size: 20, weight: 700, spacing: -0.02, maxLines: 2)
                    .accessibilityAddTraits(.isHeader)
                if !editing { SheetText(address, size: 13, color: sid.muted, maxLines: 2) }
            }
            .padding(EdgeInsets(top: 4, leading: 4, bottom: 14, trailing: 4))
            VStack(spacing: 10) {
                SheetField(text: $titleText, label: t("library_bookmark_title_label"), icon: "bm")
                if editing {
                    SheetField(text: $addressText, label: t("library_bookmark_address_label"), icon: "globe", keyboard: .URL)
                }
            }
            SheetCaption(t("library_bookmark_folder_label")).padding(.top, 16)
            FolderPicker(folders: folders, selected: folder, onSelect: { folder = $0 }, onNewFolder: onNewFolder)
            if failed {
                SheetText(t("library_save_failed"), size: 12.5, color: sid.danger, lineHeight: 1.5)
                    .padding(EdgeInsets(top: 10, leading: 4, bottom: 0, trailing: 4))
            }
            VStack(spacing: 10) {
                SheetButton(t("common_save"), kind: .primary) { onSave(dismiss) }
                if editing {
                    SheetButton(t("library_remove_bookmark"), kind: .danger) { onRemove(dismiss) }
                }
                SheetButton(t("common_cancel")) { dismiss() }
            }
            .padding(.top, 16)
        }
    }
}

/// Single choice among "Top level" and every folder, scrolling when there are many.
private struct FolderPicker: View {
    let folders: [MobileFolder]
    let selected: [UInt32]
    let onSelect: ([UInt32]) -> Void
    let onNewFolder: () -> Void

    var body: some View {
        // Every row is 54 pt (none has a second line), so the list is as tall as its rows up to 240 pt, then it scrolls.
        let rows = CGFloat(folders.count + 2)
        ScrollView(.vertical, showsIndicators: false) {
            SheetList {
                FolderChoice(label: t("library_top_level"), icon: "bm", chosen: selected.isEmpty) { onSelect([]) }
                ForEach(folders, id: \.path) { item in
                    FolderChoice(label: item.name, icon: "folder", chosen: item.path == selected) { onSelect(item.path) }
                }
                SheetRow(t("library_new_folder"), icon: "plus", action: onNewFolder)
            }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(rows * 54, 240))
        .clipShape(RoundedRectangle(cornerRadius: 18))
    }
}

/// One choice of the folder list: a check in the accent colour marks the chosen one.
private struct FolderChoice: View {
    @Environment(\.sid) private var sid
    let label: String
    let icon: String
    let chosen: Bool
    let onChoose: () -> Void

    var body: some View {
        SheetRow(label, icon: icon, selected: chosen, action: onChoose) {
            if chosen { SidIcon("check", size: 22, tint: sid.accent) }
        }
    }
}

/// Asks for the name of a new folder in a sheet over this one: the field, with the keyboard up, and the buttons.
private struct NewFolderSheet: View {
    let onConfirm: (String) -> Void
    let onDismiss: () -> Void

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: t("library_new_folder")) { NewFolderBody(onConfirm: onConfirm) }
    }
}

private struct NewFolderBody: View {
    @Environment(\.sheetDismiss) private var dismiss
    let onConfirm: (String) -> Void
    @State private var name = ""

    var body: some View {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        SheetText(t("library_new_folder"), size: 20, weight: 700, spacing: -0.02, maxLines: 3)
            .accessibilityAddTraits(.isHeader)
            .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
        SheetField(text: $name, label: t("library_folder_name"), icon: "folder", autofocus: true) {
            if !trimmed.isEmpty { dismiss(then: { onConfirm(trimmed) }) }
        }
        .padding(.top, 8)
        VStack(spacing: 10) {
            SheetButton(t("library_create"), kind: .primary) { dismiss(then: { onConfirm(trimmed) }) }
                .disabled(trimmed.isEmpty)
            SheetButton(t("common_cancel")) { dismiss() }
        }
        .padding(.top, 16)
    }
}
