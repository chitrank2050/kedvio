import SwiftUI

struct DashboardView: View {
  @ObservedObject var model: AppModel
  let showSettings: () -> Void
  let showIntegrations: () -> Void

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 20) {
        Text("Dashboard").font(.largeTitle.bold())
        Text("Your local Kedvio engine, configuration and recorded results.")
          .foregroundStyle(.secondary)
        GroupBox("Engine connection") {
          VStack(alignment: .leading, spacing: 8) {
            if let core = model.inspection.value {
              Label("Compatible core · \(core.coreVersion)", systemImage: "checkmark.circle")
              Text(core.executable).font(.caption).textSelection(.enabled)
              Text("State: \(core.root)").font(.caption).textSelection(.enabled)
              if model.inspection.isStale {
                Text("Last verified connection is stale. Refresh before making changes.")
                  .foregroundStyle(.orange)
              }
            } else {
              Text(model.configured ? "Connection not verified" : "Connect a Kedvio engine")
              Text(
                model.inspection.error
                  ?? "Select a trusted CLI in Settings, then refresh. No workspace is required."
              )
              .font(.callout).foregroundStyle(.secondary)
              Button("Open installation settings", action: showSettings)
            }
          }.frame(maxWidth: .infinity, alignment: .leading).padding(6)
        }
        if let core = model.inspection.value {
          GroupBox("Integration configuration") {
            VStack(alignment: .leading, spacing: 12) {
              ForEach(core.integrations) { integration in
                HStack {
                  VStack(alignment: .leading) {
                    Text(integration.title).fontWeight(.medium)
                    Text(integration.mechanismLabel).font(.caption).foregroundStyle(.secondary)
                  }
                  Spacer()
                  Text(integration.status.label)
                }
              }
              Text("Verified configuration does not establish recent execution or savings.")
                .font(.caption).foregroundStyle(.secondary)
              Button("Review integrations", action: showIntegrations)
            }.padding(6)
          }
          GroupBox("Measurement consent") {
            VStack(alignment: .leading, spacing: 6) {
              Text("Output reduction: \(core.consent.ordinary.label)")
              Text("Claude cache observations: \(core.consent.claude.label)")
              Text("Codex cache observations: \(core.consent.codex.label)")
              Text(
                "Opening Kedvio enables no collection. Historical reports can remain after configuration changes."
              )
              .font(.caption).foregroundStyle(.secondary)
            }.frame(maxWidth: .infinity, alignment: .leading).padding(6)
          }
        }
        if let operations = model.inspection.value?.operations {
          OperationHistoryView(operations: operations)
        }
        OverviewView(model: model)
        Button("Open terminal dashboard") { model.openDashboard() }.disabled(!model.configured)
      }.padding(24).frame(maxWidth: 850, alignment: .leading)
    }
  }
}
