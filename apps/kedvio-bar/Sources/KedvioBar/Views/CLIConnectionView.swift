import SwiftUI

/// Both installation orders use the same app-owned draft and reviewed installation.
struct CLIConnectionView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var setup: CLISetupCoordinator
  @StateObject private var details = DisclosureState()
  init(model: AppModel) {
    self.model = model
    setup = model.cliSetup
  }
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      if let core = model.inspection.value {
        KedvioPanel {
          Label(
            model.inspection.isStale
              ? "Last inspected CLI · \(core.coreVersion) · stale"
              : "CLI connected · \(core.coreVersion)",
            systemImage: model.inspection.isStale ? "exclamationmark.circle" : "checkmark.circle"
          )
          .font(KedvioTypography.section)
          Text("Your existing configuration and measurement choices are shared with the CLI.")
            .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
          SelectablePath(path: core.executable)
          if model.inspection.isStale {
            Text(
              "This is the last successful inspection. Refresh before relying on its current configuration."
            )
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          }
        }
      } else {
        Text(
          "One local CLI, with a native interface. It continues working when you close or remove this app."
        )
        .foregroundStyle(KedvioStyle.secondary)
        if let engine = model.packagedEngine {
          if setup.resolving {
            ProgressView("Checking the official release…").controlSize(.small)
            Button("Cancel check") { setup.invalidate() }
          } else if let release = setup.release, let root = setup.releaseRoot {
            KedvioPanel {
              Text("Kedvio CLI \(release.version)").font(KedvioTypography.section)
              Text("Official Apple Silicon release · checksum verification before installation")
                .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
              SelectablePath(path: release.destination)
              Button("Review download and installation…") {
                model.reviewReleaseInstallation(release, root: root)
              }
              .buttonStyle(KedvioPrimaryButtonStyle()).disabled(model.busy)
              Button("Check again") {
                setup.resolve(engine: engine, home: model.currentConnection.home)
              }.buttonStyle(.borderless)
            }
          } else {
            Button("Install Kedvio CLI…") {
              setup.resolve(engine: engine, home: model.currentConnection.home)
            }
            .buttonStyle(KedvioPrimaryButtonStyle()).disabled(model.busy)
            Text(
              "Checks the official release first. Nothing downloads or installs until you review and apply."
            )
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          }
          if let message = setup.message {
            InlineNotice(message: message)
            Button("Review bundled CLI \(engine.version)…") {
              model.reviewEngineInstallation(rootPath: setup.rootDraft)
            }.disabled(model.busy)
          }
        } else {
          InlineNotice(
            message:
              "This build has no verified bootstrap CLI. Choose an existing trusted executable below."
          )
        }
      }
      Button("Use existing CLI…") { chooseExecutable() }.disabled(model.busy || setup.resolving)
      ForEach(model.existingEngines, id: \.path) { candidate in
        HStack {
          SelectablePath(path: candidate.path)
          Button("Inspect") {
            model.selectConnection(executablePath: candidate.path, rootPath: setup.rootDraft)
          }
        }.disabled(model.busy || setup.resolving)
      }
      DisclosureGroup("Connection details", isExpanded: $details.expanded) {
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          TextField("Absolute CLI executable", text: $setup.executableDraft).textFieldStyle(
            .roundedBorder)
          TextField("Absolute state directory", text: $setup.rootDraft).textFieldStyle(
            .roundedBorder)
          HStack {
            Button("Choose state location…") {
              let panel = NSOpenPanel()
              panel.canChooseFiles = false
              panel.canChooseDirectories = true
              panel.canCreateDirectories = true
              if panel.runModal() == .OK, let url = panel.url { setup.rootDraft = url.path }
            }
            Spacer()
            Button("Validate connection") {
              model.selectConnection(
                executablePath: setup.executableDraft, rootPath: setup.rootDraft)
            }
          }
          Text(
            "A custom KEDVIO_ROOT exported in another terminal cannot be inferred. Choose that state location explicitly; separate locations are never merged."
          )
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }.padding(.top, KedvioSpacing.medium).disabled(model.busy || setup.resolving)
      }
      if model.selectingConnection {
        ProgressView("Validating the selected CLI…").controlSize(.small)
      }
      if let error = model.connectionError { InlineNotice(message: error) }
    }
  }
  private func chooseExecutable() {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = false
    panel.canChooseFiles = true
    panel.message = "Choose the trusted Kedvio executable to inspect."
    if panel.runModal() == .OK, let url = panel.url {
      setup.executableDraft = url.path
      model.selectConnection(executablePath: url.path, rootPath: setup.rootDraft)
    }
  }
}
