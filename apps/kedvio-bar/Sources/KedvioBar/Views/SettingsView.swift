import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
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
        }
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
        }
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
        }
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
        }
        HStack {
          Text("New to Kedvio?").foregroundStyle(KedvioStyle.secondary)
          Spacer()
          Button("Getting started…") { model.replayWelcome() }.disabled(model.busy)
        }.font(KedvioTypography.caption)
        DisclosureGroup("Advanced connection") {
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
              VStack(alignment: .leading, spacing: KedvioSpacing.small) {
                Text("CLI executable").font(KedvioTypography.bodyEmphasis)
                TextField("Absolute CLI path", text: $model.executable)
                  .textFieldStyle(.roundedBorder).accessibilityIdentifier("cli-path")
                Button("Choose executable…") {
                  let panel = NSOpenPanel()
                  panel.canChooseDirectories = false
                  panel.allowsMultipleSelection = false
                  if panel.runModal() == .OK, let url = panel.url { model.executable = url.path }
                }
              }
              VStack(alignment: .leading, spacing: KedvioSpacing.small) {
                Text("State directory").font(KedvioTypography.bodyEmphasis)
                TextField("Kedvio state root", text: $model.root).textFieldStyle(.roundedBorder)
                Button("Choose directory…") {
                  let panel = NSOpenPanel()
                  panel.canChooseDirectories = true
                  panel.canChooseFiles = false
                  if panel.runModal() == .OK, let url = panel.url { model.root = url.path }
                }
              }
              Text(
                "App-bundle and staging paths cannot be used for ordinary management. Selecting a different core or root discards stale reviews."
              )
              .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            }.padding(.top, 16)
          }
        }.font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary).disabled(model.busy)
      }
    }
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
