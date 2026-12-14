import SwiftUI

/// The agent's settings (docs/agent-core.md H4.5): the provider of the person's model key, the key, and the models it
/// runs. The key is kept in the Keychain (`AgentPrefs`); a blank model is Sid's default for driving the page and the
/// provider's own for the quick decisions.
struct AgentSettingsPage: View {
    @ObservedObject private var prefs = AgentPrefs.shared
    private let providers: [(value: MobileKeyProvider, label: String)] = [(.openRouter, "OpenRouter"), (.openAi, "OpenAI")]

    var body: some View {
        SettingsGroup(title: t("ios_agent_provider_heading")) {
            SettingsSegmented(options: providers, selected: prefs.provider) { prefs.provider = $0 }
                .padding(.bottom, 12)
            SettingsCard {
                SettingsField(label: t("ios_agent_key"), text: $prefs.key, secret: true, prompt: t("ios_agent_key_hint"))
            }
            SettingsNote(t("ios_agent_note"))
        }
        SettingsGroup(title: t("ios_agent_models_heading")) {
            SettingsCard {
                SettingsField(label: t("ios_agent_driving"), text: $prefs.drivingModel, prompt: defaultAgentModel())
                SettingsField(label: t("ios_agent_decision"), text: $prefs.decisionModel, prompt: t("ios_agent_decision_hint"))
            }
        }
    }
}
