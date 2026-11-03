import SwiftUI

struct DashboardView: View {
  @ObservedObject var model: AppModel
  let showSettings: () -> Void
  let showIntegrations: (String?) -> Void
  let showWorkspace: () -> Void
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 24) {
        PageHeading(
          title: "Overview", subtitle: "Local results and integration setup."
        )
        if let core = model.inspection.value {
          if model.inspection.isStale {
            InlineNotice(
              message: "Inspection is stale. Refresh before reviewing changes.",
              symbol: "exclamationmark.circle")
          }
          OverviewView(model: model)
          VStack(alignment: .leading, spacing: 16) {
            HStack {
              Text("Your integrations").font(.headline)
              Spacer()
              Button("Manage") { showIntegrations(nil) }.buttonStyle(.borderless)
            }
            ForEach(ClientGroup.group(core.integrations)) { group in
              Button {
                showIntegrations(group.client)
              } label: {
                HStack(spacing: 12) {
                  Image(systemName: "terminal").foregroundStyle(.secondary).accessibilityHidden(
                    true)
                  Text(group.title).font(.callout.weight(.medium))
                  Spacer()
                  StatusPill(
                    title: group.summary,
                    tone: group.needsReview || group.unavailable
                      ? .warning : group.configuredCount > 0 ? .verified : .neutral)
                  Image(systemName: "chevron.right").font(.caption).foregroundStyle(.secondary)
                }.contentShape(Rectangle())
              }.buttonStyle(.plain)
              Divider()
            }
            Text("Configuration status verifies setup, not recent execution.")
              .font(.caption).foregroundStyle(.secondary)
          }
        } else {
          KedvioPanel {
            VStack(alignment: .leading, spacing: 22) {
              EmptyState(
                title: "Make room for better context",
                message:
                  "Connect Kedvio to set up your tools, inspect local results and prepare workspace context. A workspace is only needed when you pack one.",
                symbol: "shippingbox")
              Button("Set up Kedvio", action: showSettings).buttonStyle(.borderedProminent)
                .controlSize(.large)
              if let error = model.inspection.error {
                InlineNotice(message: error, symbol: "exclamationmark.circle")
              }
            }
          }
          KedvioPanel {
            InlineNotice(
              message:
                "Opening this app starts no collection. Your CLI and configured integrations work independently of the app.",
              symbol: "lock.shield")
          }
        }
        Divider()
        Button(action: showWorkspace) { Label("Pack a workspace…", systemImage: "folder") }
          .buttonStyle(.borderless).disabled(!model.configured || model.busy)
        OperationHistoryView(operations: model.visibleOperations)
        if let error = model.actionError {
          InlineNotice(message: error, symbol: "exclamationmark.circle")
        }
      }.padding(28).frame(maxWidth: 1040, alignment: .leading).frame(maxWidth: .infinity)
    }
  }
}
