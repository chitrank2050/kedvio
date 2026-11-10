import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation = .shared
  var navigate: (AppSection, String?) -> Void = { _, _ in }
  /// Mirrors Preferences.appearancePreference via the same UserDefaults key.
  @AppStorage("appearancePreference") private var appearance: String = "system"
  var body: some View {
    ScrollView {
      PageContent(maximumWidth: 800) {
        Text("Your installation, appearance and measurement choices.")
          .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Installation")
          KedvioPanel(inset: 0) {
            VStack(spacing: 0) {
              OnboardingView(model: model, embedded: true)
              if model.inspection.value?.managementActions?.contains("link-terminal") == true {
                Divider().padding(.leading, KedvioGeometry.rowTextInset)
                SettingsRow(
                  symbol: "terminal", title: "Terminal command",
                  subtitle: "Optional user-local link"
                ) {
                  Button("Review link…") { model.reviewTerminalLink() }
                    .disabled(model.busy || model.inspection.isStale)
                }
              }
            }
          }
        }.id("installation")
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Appearance")
          KedvioPanel(inset: 0) {
            SettingsRow(
              symbol: "paintbrush", title: "App appearance",
              subtitle: "Applies to all Kedvio windows"
            ) {
              Picker("Appearance", selection: $appearance) {
                Text("System").tag("system")
                Text("Light").tag("light")
                Text("Dark").tag("dark")
              }.labelsHidden().frame(width: 110)
            }
          }
        }.id("appearance")
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Refresh")
          KedvioPanel(inset: 0) {
            SettingsRow(
              symbol: "arrow.clockwise", title: "Local reports",
              subtitle: "Manual or every 60 seconds"
            ) {
              Picker("Refresh frequency", selection: $model.automaticRefresh) {
                Text("Manual").tag(false)
                Text("Every 60 seconds").tag(true)
              }.labelsHidden().frame(width: 155)
            }
          }
        }.id("refresh")
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Measurement")
          KedvioPanel(inset: 0) {
            VStack(spacing: 0) {
              if let consent = model.inspection.value?.consent {
                consentRow(
                  "Output reduction", symbol: "line.3.horizontal.decrease", consent.ordinary)
                Divider().padding(.leading, KedvioGeometry.rowTextInset)
                consentRow("Claude cache observations", symbol: "sun.max", consent.claude)
                Divider().padding(.leading, KedvioGeometry.rowTextInset)
                consentRow("Codex cache observations", symbol: "command", consent.codex)
              } else {
                InlineNotice(message: "Inspect a core to read measurement choices.").padding(
                  KedvioSpacing.content)
              }
            }
          }
          Text("Managed through the CLI. Opening or refreshing the app enables no collection.")
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }.id("measurement")
        HStack {
          Button("Measurement details") { navigate(.measurements, nil) }
          Spacer()
          Button("Diagnostics") { navigate(.diagnostics, nil) }
        }.id("support")
        HStack {
          Text("New to Kedvio?").foregroundStyle(KedvioStyle.secondary)
          Spacer()
          Button("Getting started…") { model.replayWelcome() }.disabled(model.busy)
        }.font(KedvioTypography.caption)
        if let error = model.connectionError {
          InlineNotice(message: error, symbol: "exclamationmark.circle")
        }
        DisclosureGroup("Change CLI location and state…") {
          KedvioPanel {
            VStack(alignment: .leading, spacing: KedvioSpacing.content) {
              Text(
                "Select a trusted executable. Listed candidates are not executed until you choose one."
              )
              .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
              ForEach(model.existingEngines, id: \.path) { candidate in
                HStack {
                  SelectablePath(path: candidate.path)
                  Spacer()
                  Button("Use and inspect") { model.selectExistingEngine(candidate) }
                }
              }
              ConnectionEditorView(model: model)
              Text(
                "App-bundle and staging paths cannot be used for ordinary management. Selecting a different core or root discards stale reviews."
              )
              .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            }.padding(.top, 16)
          }
        }.font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary).disabled(model.busy)
      }
    }.scrollPosition(
      id: Binding(
        get: { navigation.scrollAnchors[.settings] },
        set: { navigation.scrollAnchors[.settings] = $0 }))
  }
  private func sectionTitle(_ title: String) -> some View {
    Text(title).font(KedvioTypography.section)
      .foregroundStyle(KedvioStyle.ink).accessibilityAddTraits(.isHeader)
  }
  private func consentRow(_ title: String, symbol: String, _ state: CollectionState) -> some View {
    SettingsRow(symbol: symbol, title: title) {
      Text(state == .enabled ? "On" : state == .unavailable ? "Unavailable" : "Off")
        .font(.system(size: 12, weight: .medium))
        .foregroundStyle(state == .enabled ? KedvioStyle.success : KedvioStyle.secondary)
        .help(state.label)
    }
  }
}
