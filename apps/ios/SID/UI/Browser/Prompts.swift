import SwiftUI

/// A site asks for the camera or the microphone.
struct PermissionPromptSheet: View {
    let ask: PermissionAsk
    let decide: (Bool, Bool) -> Void
    @State private var remember = false

    var body: some View {
        VStack(spacing: 16) {
            Text(t("prompt_permission_title")).font(.headline)
            Text(message).multilineTextAlignment(.center)
            if ask.canRemember {
                Toggle(t("prompt_permission_remember"), isOn: $remember).padding(.horizontal)
            }
            HStack(spacing: 12) {
                Button { decide(false, remember) } label: { Text(t("common_block")).frame(maxWidth: .infinity) }
                    .buttonStyle(.bordered)
                Button { decide(true, remember) } label: { Text(t("common_allow")).frame(maxWidth: .infinity) }
                    .buttonStyle(.borderedProminent)
            }
            .controlSize(.large)
        }
        .padding(24)
        .presentationDetents([.height(ask.canRemember ? 300 : 240)])
        .interactiveDismissDisabled()
    }

    private var message: String {
        let names = ask.permissions.map { permission -> String in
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

/// The long-press menu of a link or an image.
struct LinkSheet: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    let target: LinkTarget
    /// Runs after the sheet has closed (the share sheet cannot open over a sheet that is going away).
    let then: (@escaping () -> Void) -> Void

    var body: some View {
        NavigationStack {
            List {
                if let link = target.link {
                    Section {
                        Text(link).font(.footnote).foregroundStyle(.secondary).lineLimit(3).textSelection(.enabled)
                        action("plus.square", t("common_open_in_new_tab")) {
                            store.openTab(link, inPrivate: store.state.privateMode, background: true)
                            store.toast(t("browser_opened_new_tab"))
                        }
                        if !target.isPrivate {
                            action("eyeglasses", t("common_open_in_private_tab")) {
                                store.openTab(link, inPrivate: true, background: true)
                                store.toast(t("browser_opened_private_tab"))
                            }
                        }
                        action("doc.on.doc", t("common_copy_link")) { store.copyLink(link) }
                        action("square.and.arrow.up", t("link_share_link")) { store.shareLink(link) }
                        if !target.isPrivate && syncEnabled() && isWebPage(address: link) {
                            action("paperplane", t("menu_send_to_device")) {
                                store.overlay = .sendTab(title: target.text, address: link)
                            }
                        }
                    } header: { Text(t("link_section_link")) }
                }
                if let image = target.image {
                    Section {
                        if target.link == nil {
                            Text(image).font(.footnote).foregroundStyle(.secondary).lineLimit(3).textSelection(.enabled)
                        }
                        action("photo", t("link_open_image_in_new_tab")) {
                            store.openTab(image, inPrivate: store.state.privateMode, background: true)
                            store.toast(t("browser_opened_new_tab"))
                        }
                        action("photo.badge.arrow.down", t("ios_link_save_to_photos")) { store.saveImageToPhotos(image) }
                        action("arrow.down.circle", t("link_download_image")) { store.downloadImage(image) }
                        action("doc.on.doc", t("ios_link_copy_image_address")) { store.copyText(image) }
                    } header: { Text(t("link_section_image")) }
                }
            }
            .navigationTitle(target.text.isEmpty ? t("browser_link_label") : target.text)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("common_close")) { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
    }

    private func action(_ symbol: String, _ title: String, _ run: @escaping () -> Void) -> some View {
        Button {
            then(run)
            dismiss()
        } label: { Label(title, systemImage: symbol) }
            .foregroundStyle(.primary)
    }
}

extension View {
    /// The questions that wait for an answer: a risky download, a bookmarks file. A button is told which question it
    /// answers (not looked up later), because SwiftUI may close the alert before it runs the button.
    func browserAlerts(_ store: BrowserStore) -> some View {
        self
            .alert(
                t("prompt_download_title"),
                isPresented: Binding(
                    get: { store.pendingDownload != nil },
                    set: { shown in if !shown { Task { @MainActor in store.dismissDownloadPrompt() } } }
                ),
                presenting: store.pendingDownload
            ) { pending in
                Button(t("prompt_download_confirm"), role: .destructive) { store.answerDownload(pending, accepted: true) }
                Button(t("common_cancel"), role: .cancel) { store.answerDownload(pending, accepted: false) }
            } message: { pending in
                Text("\(pending.fileName)\n" + t("prompt_download_from", pending.host) + "\n"
                    + (pending.warning == .dangerous ? t("prompt_download_dangerous") : t("prompt_download_insecure")))
            }
            .alert(
                t("browser_import_title"),
                isPresented: Binding(
                    get: { store.pendingImport != nil },
                    set: { shown in
                        if !shown, let pending = store.pendingImport {
                            Task { @MainActor in store.cancelImport(pending) }
                        }
                    }
                ),
                presenting: store.pendingImport
            ) { pending in
                Button(t("browser_import_confirm")) { store.confirmImport(pending) }
                Button(t("common_cancel"), role: .cancel) { store.cancelImport(pending) }
            } message: { pending in
                Text(t("browser_import_message", pending.name))
            }
    }
}
