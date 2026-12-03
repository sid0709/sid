import SwiftUI
import WebKit

struct BrowserView: View {
    @StateObject private var browser = BrowserStore()
    @State private var address = ""
    @FocusState private var editing: Bool

    var body: some View {
        VStack(spacing: 0) {
            tabStrip
            addressBar
            Divider()
            if let tab = browser.state.active {
                PageViewport(webView: browser.page(for: tab))
                    .id(tab.id)
            }
        }
        .background(.background)
        .onChange(of: browser.state.active?.id, initial: true) {
            syncAddress()
        }
        .onChange(of: browser.state.active?.address) {
            if !editing { syncAddress() }
        }
    }

    private var tabStrip: some View {
        HStack {
            ScrollView(.horizontal) {
                HStack(spacing: 6) {
                    ForEach(browser.state.tabs, id: \.id) { tab in
                        HStack(spacing: 10) {
                            Button { browser.select(tab) } label: {
                                Text(tab.title).lineLimit(1).frame(maxWidth: 120, alignment: .leading)
                            }
                            Button("Close tab", systemImage: "xmark") { browser.close(tab) }
                                .labelStyle(.iconOnly)
                        }
                        .padding(9)
                        .background(tab.id == browser.state.active?.id ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.12))
                        .clipShape(.rect(cornerRadius: 8))
                    }
                }
            }
            .scrollIndicators(.hidden)
            Button("New tab", systemImage: "plus") {
                browser.open()
                syncAddress()
                editing = true
            }
            .labelStyle(.iconOnly)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
    }

    private var addressBar: some View {
        HStack(spacing: 12) {
            Button("Back", systemImage: "chevron.left", action: browser.back)
                .disabled(browser.state.active?.canGoBack != true)
            Button("Forward", systemImage: "chevron.right", action: browser.forward)
                .disabled(browser.state.active?.canGoForward != true)
            TextField("Search or enter address", text: $address)
                .textFieldStyle(.roundedBorder)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.go)
                .focused($editing)
                .onSubmit {
                    editing = false
                    browser.navigate(address)
                }
            Button(
                browser.state.active?.loading == true ? "Stop" : "Reload",
                systemImage: browser.state.active?.loading == true ? "xmark" : "arrow.clockwise",
                action: browser.reload
            )
        }
        .labelStyle(.iconOnly)
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
    }

    private func syncAddress() {
        let value = browser.state.active?.address ?? ""
        address = value == "about:blank" ? "" : value
    }
}

private struct PageViewport: UIViewRepresentable {
    let webView: WKWebView

    func makeUIView(context: Context) -> WKWebView { webView }
    func updateUIView(_ view: WKWebView, context: Context) {}
}
