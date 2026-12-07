import SwiftUI

/// Saves a page as a bookmark, in a folder the person picks. When the page is bookmarked already the same sheet
/// edits it (title, address, folder) and can remove it.
struct AddBookmarkSheet: View {
    let title: String
    let address: String

    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        // What is already saved is read here, so that the form starts with it and does not jump when it appears.
        AddBookmarkForm(
            title: title,
            address: address,
            existing: store.library.findBookmark(address: address),
            folders: store.library.bookmarkFolders()
        )
    }
}

private struct AddBookmarkForm: View {
    let address: String

    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    /// What was saved when the sheet opened. Kept as it was, so that saving a new bookmark does not turn the sheet
    /// into an edit sheet while it closes.
    @State private var existing: MobileBookmark?
    @State private var titleText: String
    @State private var addressText: String
    @State private var folder: [UInt32]
    @State private var folders: [MobileFolder]
    @State private var failed = false
    @State private var askingNewFolder = false
    @State private var newFolderName = ""

    init(title: String, address: String, existing: MobileBookmark?, folders: [MobileFolder]) {
        self.address = address
        _existing = State(initialValue: existing)
        _titleText = State(initialValue: existing?.title ?? title)
        _addressText = State(initialValue: address)
        _folder = State(initialValue: existing?.place.folder ?? [])
        _folders = State(initialValue: folders)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(t("library_bookmark_title_label"), text: $titleText)
                        .submitLabel(.done)
                    if existing != nil {
                        TextField(t("library_bookmark_address_label"), text: $addressText)
                            .keyboardType(.URL)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                    } else {
                        Text(address)
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                            .lineLimit(2)
                            .truncationMode(.middle)
                    }
                }
                Section(t("library_bookmark_folder_label")) {
                    Picker(t("library_bookmark_folder_label"), selection: $folder) {
                        Text(t("library_top_level")).tag([UInt32]())
                        ForEach(folders, id: \.path) { item in
                            Text(item.name).tag(item.path)
                        }
                    }
                    .pickerStyle(.inline)
                    .labelsHidden()
                    Button {
                        newFolderName = ""
                        askingNewFolder = true
                    } label: {
                        Label(t("library_new_folder"), systemImage: "folder.badge.plus")
                    }
                }
                if failed {
                    Section {
                        Text(t("library_save_failed"))
                            .font(.subheadline)
                            .foregroundStyle(.red)
                    }
                }
                if let existing {
                    Section {
                        Button(role: .destructive) {
                            if store.library.removeBookmark(place: existing.place) { store.libraryChanged() }
                            dismiss()
                        } label: {
                            Text(t("library_remove_bookmark"))
                        }
                    }
                }
            }
            .navigationTitle(existing == nil ? t("library_add_bookmark") : t("library_edit_bookmark"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(t("common_cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("common_save")) { save() }
                        .fontWeight(.semibold)
                }
            }
            .onChange(of: titleText) { failed = false }
            .onChange(of: addressText) { failed = false }
            .alert(t("library_new_folder"), isPresented: $askingNewFolder) {
                TextField(t("library_folder_name"), text: $newFolderName)
                Button(t("library_create")) { createFolder() }
                Button(t("common_cancel"), role: .cancel) {}
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func save() {
        let library = store.library
        let trimmedAddress = addressText.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedTitle = titleText.trimmingCharacters(in: .whitespacesAndNewlines)
        let newTitle = trimmedTitle.isEmpty ? trimmedAddress : trimmedTitle
        guard let existing else {
            if library.addBookmark(title: newTitle, address: address, folder: folder) {
                store.libraryChanged()
                dismiss()
            } else {
                failed = true
            }
            return
        }
        // Editing keeps the place valid; only moving to another folder changes it, so that comes last.
        guard library.editBookmark(place: existing.place, title: newTitle, address: trimmedAddress) else {
            failed = true
            return
        }
        let moved = folder == existing.place.folder || library.moveBookmark(place: existing.place, folder: folder)
        store.libraryChanged()
        if moved { dismiss() } else { failed = true }
    }

    /// The new folder is made inside the one that is chosen. Existing paths do not move, so the new folder is the
    /// one path that was not there before.
    private func createFolder() {
        let library = store.library
        let before = Set(folders.map(\.path))
        let name = newFolderName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard library.addBookmarkFolder(parent: folder, title: name) else {
            failed = true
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
