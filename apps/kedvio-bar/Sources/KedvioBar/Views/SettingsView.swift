import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    Form {
      Section("Kedvio installation") {
        TextField("Absolute CLI path", text: $model.executable)
          .textFieldStyle(.roundedBorder).accessibilityIdentifier("cli-path")
        Button("Choose executable…") {
          let panel = NSOpenPanel()
          panel.canChooseDirectories = false
          panel.allowsMultipleSelection = false
          if panel.runModal() == .OK, let url = panel.url { model.executable = url.path }
        }
        TextField("Kedvio state root", text: $model.root).textFieldStyle(.roundedBorder)
        Button("Choose state root…") {
          let panel = NSOpenPanel()
          panel.canChooseDirectories = true
          panel.canChooseFiles = false
          if panel.runModal() == .OK, let url = panel.url { model.root = url.path }
        }
        Text(
          "Select a trusted installed binary. This app does not install, update or repair tools."
        )
        .font(.caption).foregroundStyle(.secondary)
      }.disabled(model.busy)
      Section("Report refresh") {
        Toggle("Read aggregate reports every 60 seconds while open", isOn: $model.automaticRefresh)
        Text(
          "Off means manual refresh only. Sleep pauses refresh. This never ingests transcripts or enables consent."
        )
        .font(.caption).foregroundStyle(.secondary)
      }
      Section("Collection stays under your control") {
        Text(
          "Usage collection is optional. Use Kedvio's documented CLI consent commands to enable it separately for each source. The app reads exported aggregates and never opens raw transcripts."
        )
        .font(.callout)
      }
    }.formStyle(.grouped).padding().frame(width: 550, height: 450)
  }
}
