import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      PageContent {
        PageHeading(
          title: "Settings",
          subtitle: "Your installation, refresh preferences and collection choices.")
        VStack(alignment: .leading, spacing: 12) {
          Text("Installation").font(.headline)
          OnboardingView(model: model)
          if model.inspection.value?.managementActions?.contains("link-terminal") == true {
            KedvioPanel {
              HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                  Text("Terminal command").font(.callout.weight(.medium))
                  Text("Optional user-local link. Leaves other installations intact.")
                    .font(.caption).foregroundStyle(KedvioStyle.secondary)
                }.frame(maxWidth: .infinity, alignment: .leading)
                Button("Review link…") { model.reviewTerminalLink() }
                  .disabled(model.busy || model.inspection.isStale)
              }
            }
          }
        }
        VStack(alignment: .leading, spacing: 12) {
          Text("Refresh").font(.headline)
          KedvioPanel {
            HStack(spacing: 16) {
              VStack(alignment: .leading, spacing: 4) {
                Text("Read local reports").font(.callout.weight(.medium))
                Text("Does not enable collection or read raw transcripts.").font(.caption)
                  .foregroundStyle(KedvioStyle.secondary)
              }.frame(maxWidth: .infinity, alignment: .leading)
              Picker("Refresh frequency", selection: $model.automaticRefresh) {
                Text("Manual").tag(false)
                Text("Every 60 seconds").tag(true)
              }.labelsHidden().frame(width: 165)
            }
          }
        }
        VStack(alignment: .leading, spacing: 12) {
          Text("Measurement").font(.headline)
          KedvioPanel {
            VStack(spacing: 12) {
              if let consent = model.inspection.value?.consent {
                consentRow("Output reduction", consent.ordinary)
                Divider()
                consentRow("Claude cache observations", consent.claude)
                Divider()
                consentRow("Codex cache observations", consent.codex)
              } else {
                InlineNotice(
                  message: "Consent is unavailable until the selected core can be inspected.")
              }
            }
          }
          Text("Collection is managed through the CLI. Opening this app enables none of it.")
            .font(.caption).foregroundStyle(KedvioStyle.secondary)
        }
        KedvioPanel {
          DisclosureGroup("Advanced connection") {
            VStack(alignment: .leading, spacing: 18) {
              Text(
                "Select a trusted executable. Listed candidates are not executed until you choose one."
              )
              .font(.callout).foregroundStyle(KedvioStyle.secondary)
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
              .font(.caption).foregroundStyle(KedvioStyle.secondary)
            }.padding(.top, 16)
          }.font(.callout)
        }.disabled(model.busy)
      }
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
