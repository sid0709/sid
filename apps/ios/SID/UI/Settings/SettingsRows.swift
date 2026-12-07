import SwiftUI

// Rows every Settings page is made of. One row is one touch target and one VoiceOver element: a switch or a
// choice reads its title and its explanation together, and says whether it is on or selected.

/// A title with a smaller line under it, and an optional symbol before it.
struct SettingsSummaryRow: View {
    let title: String
    var summary: String?
    var systemImage: String?

    var body: some View {
        HStack(spacing: 12) {
            if let systemImage {
                Image(systemName: systemImage)
                    .font(.title3)
                    .foregroundStyle(.tint)
                    .frame(width: 28)
                    .accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.body)
                if let summary, !summary.isEmpty {
                    Text(summary)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// A row with a switch at its end.
struct SettingsToggleRow: View {
    let title: String
    var summary: String?
    @Binding var isOn: Bool

    var body: some View {
        Toggle(isOn: $isOn) {
            SettingsSummaryRow(title: title, summary: summary)
        }
    }
}

/// One choice of a list: the chosen one has a check mark and is announced as selected.
struct SettingsRadioRow: View {
    let title: String
    var summary: String?
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                SettingsSummaryRow(title: title, summary: summary)
                Spacer(minLength: 8)
                if selected {
                    Image(systemName: "checkmark")
                        .foregroundStyle(.tint)
                        .accessibilityHidden(true)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A row that only tells something, with its value at the end.
struct SettingsStaticRow: View {
    let title: String
    var summary: String?
    var value: String?

    var body: some View {
        HStack(spacing: 8) {
            SettingsSummaryRow(title: title, summary: summary)
            Spacer(minLength: 8)
            if let value {
                Text(value)
                    .font(.body)
                    .foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Explaining text between rows.
struct SettingsNote: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.footnote)
            .foregroundStyle(.secondary)
    }
}
