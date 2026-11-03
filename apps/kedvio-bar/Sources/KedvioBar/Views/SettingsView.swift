import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 24) {
        PageHeading(
          title: "Settings",
          subtitle: "Your installation, refresh preferences and collection choices.")
        OnboardingView(model: model)
        KedvioPanel {
          DisclosureGroup("Advanced connection") {
            VStack(alignment: .leading, spacing: 18) {
              Text(
                "Select a trusted executable. Listed candidates are not executed until you choose one."
              )
              .font(.callout).foregroundStyle(.secondary)
              ForEach(model.existingEngines, id: \.path) { candidate in
                HStack {
                  SelectablePath(path: candidate.path)
                  Spacer()
                  Button("Use and inspect") { model.selectExistingEngine(candidate) }
                }
              }
              VStack(alignment: .leading, spacing: 8) {
                Text("CLI executable").font(.callout.weight(.medium))
                TextField("Absolute CLI path", text: $model.executable)
                  .textFieldStyle(.roundedBorder).accessibilityIdentifier("cli-path")
                Button("Choose executable…") {
                  let panel = NSOpenPanel()
                  panel.canChooseDirectories = false
                  panel.allowsMultipleSelection = false
                  if panel.runModal() == .OK, let url = panel.url { model.executable = url.path }
                }
              }
              VStack(alignment: .leading, spacing: 8) {
                Text("State directory").font(.callout.weight(.medium))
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
              .font(.caption).foregroundStyle(.secondary)
            }.padding(.top, 16)
          }.font(.callout)
        }.disabled(model.busy)
        if model.inspection.value?.managementActions?.contains("link-terminal") == true {
          KedvioPanel {
            VStack(alignment: .leading, spacing: 12) {
              Label("Terminal command", systemImage: "terminal").font(.headline)
              Text(
                "Optionally link ~/.local/bin/kedvio to your durable core. Existing unmanaged commands and PATH stay intact."
              )
              .font(.callout).foregroundStyle(.secondary)
              Button("Review terminal link…") { model.reviewTerminalLink() }
                .disabled(model.busy || model.inspection.isStale)
            }
          }
        }
        KedvioPanel {
          VStack(alignment: .leading, spacing: 10) {
            Toggle("Refresh while Kedvio is open", isOn: $model.automaticRefresh).font(.headline)
            Text(
              "Reads aggregate reports every 60 seconds and pauses during sleep. Off means manual refresh."
            )
            .font(.callout).foregroundStyle(.secondary)
          }
        }
        KedvioPanel {
          VStack(alignment: .leading, spacing: 14) {
            Label("Collection and privacy", systemImage: "lock.shield").font(.headline)
            if let consent = model.inspection.value?.consent {
              consentRow("Output reduction", consent.ordinary)
              consentRow("Claude cache observations", consent.claude)
              consentRow("Codex cache observations", consent.codex)
            }
            Text(
              "Collection is optional and managed with the CLI consent commands. Opening or refreshing this app enables no collection. The app reads aggregate exports and never opens raw transcripts."
            )
            .font(.callout).foregroundStyle(.secondary)
          }
        }
      }.padding(28).frame(maxWidth: 1040, alignment: .leading).frame(maxWidth: .infinity)
    }
  }
  private func consentRow(_ title: String, _ state: CollectionState) -> some View {
    HStack {
      Text(title).font(.callout)
      Spacer()
      StatusPill(title: state.label.capitalized, tone: state == .unavailable ? .warning : .neutral)
    }
  }
}
