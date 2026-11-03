import SwiftUI

struct IntegrationsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 18) {
        Text("Integrations").font(.largeTitle.bold())
        Text(
          "Review each proposed change before the Rust core applies it. Collection consent stays separate."
        )
        .foregroundStyle(.secondary)
        if let core = model.inspection.value {
          if core.managementActions?.contains("setup-client") == true {
            GroupBox("Catalog tool setup") {
              VStack(alignment: .leading, spacing: 8) {
                Text(
                  "Review installation, downloads and client configuration separately from optimizer controls."
                ).font(.callout)
                HStack {
                  ForEach(["claude", "codex", "opencode"], id: \.self) { client in
                    Button("Set up \(client)…") {
                      if client == "opencode" {
                        model.reviewIntegration(.setupClient, client: client)
                      } else {
                        let panel = NSOpenPanel()
                        panel.canChooseDirectories = false
                        panel.canChooseFiles = true
                        panel.allowsMultipleSelection = false
                        panel.message =
                          "Select the trusted installed client command for native plugin setup. Nothing executes until Apply."
                        if panel.runModal() == .OK, let executable = panel.url {
                          model.reviewIntegration(
                            .setupClient, client: client, clientExecutable: executable)
                        }
                      }
                    }
                  }
                }.disabled(model.busy || model.inspection.isStale)
              }.padding(8)
            }
          }
          TextField(
            "Optional immutable artifact IDs for the next MCP connection",
            text: $model.mcpArtifactIds
          )
          .textFieldStyle(.roundedBorder).disabled(model.busy)
          Text(
            "MCP entries are global client settings. Each connection requires explicit read-only workspace grants; no folder is inferred. Artifact access is limited to the IDs above."
          ).font(.caption).foregroundStyle(.secondary)
          if model.inspection.isStale {
            Text("Inspection is stale. Refresh before reviewing changes.").foregroundStyle(.orange)
          }
          ForEach(core.integrations) { integration in
            GroupBox(integration.title) {
              VStack(alignment: .leading, spacing: 8) {
                Text(integration.mechanismLabel).font(.headline)
                Text(integration.status.label)
                Text(integration.reason).font(.callout).foregroundStyle(.secondary)
                Text("Recent execution: no attributed activity evidence available.")
                  .font(.caption).foregroundStyle(.secondary)
                HStack {
                  ForEach(ManagementAction.allCases, id: \.rawValue) { action in
                    if integration.supportedActions.contains(action.rawValue) {
                      Button("Review \(action.title.lowercased())…") {
                        if action == .connectMcp {
                          let panel = NSOpenPanel()
                          panel.canChooseDirectories = true
                          panel.canChooseFiles = false
                          panel.allowsMultipleSelection = true
                          panel.message =
                            "Choose one to eight workspace folders to grant read-only MCP access."
                          if panel.runModal() == .OK {
                            model.reviewIntegration(
                              action, client: integration.client, roots: panel.urls)
                          }
                        } else {
                          model.reviewIntegration(action, client: integration.client)
                        }
                      }.disabled(
                        model.busy || model.inspection.isStale || !core.managementAvailable)
                    }
                  }
                }
              }.frame(maxWidth: .infinity, alignment: .leading).padding(8)
            }
          }
        } else {
          Text("Connect and refresh a compatible engine to inspect client configuration.")
        }
        if let operation = model.managementOperation {
          OperationHistoryView(operations: [operation])
        }
        if model.managementBusy { ProgressView("Core operation in progress…") }
        if let status = model.managementStatus { Text(status).textSelection(.enabled) }
        if model.managementBusy {
          Button("Request cancellation") { Task { await model.cancelManagement() } }
        }
      }.padding(24)
    }

  }
}
