import SwiftUI

struct DashboardView: View {
  @ObservedObject var model: AppModel
  let showSettings: () -> Void
  let showIntegrations: (String?) -> Void
  let showWorkspace: () -> Void
  var body: some View {
    ScrollView {
      PageContent {
        HStack(alignment: .top) {
          PageHeading(title: "Overview", subtitle: "A little more room for what matters.")
          Spacer()
          if let date = model.ordinary.collectedAt {
            Text("Output read \(date.formatted(date: .omitted, time: .shortened))")
              .font(.caption).foregroundStyle(KedvioStyle.secondary).padding(.top, 8)
          }
        }
        if let core = model.inspection.value {
          if model.inspection.isStale {
            InlineNotice(
              message: "Inspection is stale. Refresh before reviewing changes.",
              symbol: "exclamationmark.circle")
          }
          OverviewView(model: model)
          VStack(alignment: .leading, spacing: 12) {
            HStack {
              Text("Integrations").font(.headline)
              Spacer()
              Button("Manage") { showIntegrations(nil) }.buttonStyle(.borderless)
            }
            VStack(spacing: 0) {
              ForEach(ClientGroup.group(core.integrations)) { group in
                Button {
                  showIntegrations(group.client)
                } label: {
                  HStack(spacing: 12) {
                    ClientGlyph(client: group.client)
                    Text(group.title).font(.callout.weight(.medium))
                    Spacer()
                    StatusPill(
                      title: group.summary,
                      tone: group.needsReview || group.unavailable
                        ? .warning : group.configuredCount > 0 ? .verified : .neutral)
                    Image(systemName: "chevron.right").font(.caption).foregroundStyle(
                      KedvioStyle.secondary)
                  }.padding(.horizontal, 16).frame(minHeight: 52).contentShape(Rectangle())
                }.buttonStyle(.plain)
                if group.id != ClientGroup.group(core.integrations).last?.id { Divider() }
              }
            }.background(KedvioStyle.surface, in: RoundedRectangle(cornerRadius: 11))
              .overlay(RoundedRectangle(cornerRadius: 11).strokeBorder(KedvioStyle.border))
            Text("Configuration status verifies setup, not recent execution.")
              .font(.caption).foregroundStyle(KedvioStyle.secondary)
          }
        } else {
          KedvioPanel {
            VStack(alignment: .leading, spacing: 22) {
              EmptyState(
                title: "Make room for better context",
                message:
                  "Connect Kedvio to set up your tools, inspect local results and prepare workspace context. A workspace is only needed when you pack one.",
                symbol: "shippingbox")
              Button("Set up Kedvio", action: showSettings).buttonStyle(KedvioPrimaryButtonStyle())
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
        HStack {
          Button(action: showWorkspace) { Label("Pack a workspace…", systemImage: "folder") }
            .buttonStyle(.borderless).disabled(!model.configured || model.busy)
          Spacer()
          Text("A workspace is only needed for packing.").font(.caption).foregroundStyle(
            KedvioStyle.secondary)
        }
        OperationHistoryView(operations: model.visibleOperations)
        if let error = model.actionError {
          InlineNotice(message: error, symbol: "exclamationmark.circle")
        }
      }
    }
  }
}
