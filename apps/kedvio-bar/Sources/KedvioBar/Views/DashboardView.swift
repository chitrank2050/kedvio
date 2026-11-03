import SwiftUI

struct DashboardView: View {
  @ObservedObject var model: AppModel
  let showSettings: () -> Void
  let showIntegrations: () -> Void
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 24) {
        PageHeading(
          title: "Overview", subtitle: "Your tools, context and recorded results. All in one place."
        )
        if let core = model.inspection.value {
          connection(core)
          OverviewView(model: model)
          KedvioPanel {
            VStack(alignment: .leading, spacing: 16) {
              HStack {
                Text("Your integrations").font(.headline)
                Spacer()
                Button("Manage integrations", action: showIntegrations).buttonStyle(.borderless)
              }
              ForEach(ClientGroup.group(core.integrations)) { group in
                HStack(spacing: 12) {
                  Image(systemName: "terminal").foregroundStyle(.secondary).accessibilityHidden(
                    true)
                  Text(group.title).font(.callout.weight(.medium))
                  Spacer()
                  StatusPill(
                    title: group.summary,
                    tone: group.needsReview || group.unavailable
                      ? .warning : group.configuredCount > 0 ? .verified : .neutral)
                }
              }
              Text("Configuration status verifies setup, not recent execution.")
                .font(.caption).foregroundStyle(.secondary)
            }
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
        OperationHistoryView(operations: model.visibleOperations)
        if let error = model.actionError {
          InlineNotice(message: error, symbol: "exclamationmark.circle")
        }
      }.padding(28).frame(maxWidth: 1040, alignment: .leading).frame(maxWidth: .infinity)
    }
  }
  private func connection(_ core: CoreInspection) -> some View {
    KedvioPanel {
      HStack(alignment: .top, spacing: 14) {
        Image(systemName: "cpu").font(.title2).foregroundStyle(.secondary).accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 5) {
          Text(model.inspection.isStale ? "Refresh your connection" : "Kedvio \(core.coreVersion)")
            .font(.headline)
          Text(
            model.inspection.isStale
              ? "The last inspection is stale. Refresh before reviewing changes."
              : "Core connected. Integration settings and measurement choices are separate."
          )
          .font(.callout).foregroundStyle(.secondary)
        }.frame(maxWidth: .infinity, alignment: .leading)
        Button("Installation details", action: showSettings).buttonStyle(.borderless)
      }
    }
  }
}
