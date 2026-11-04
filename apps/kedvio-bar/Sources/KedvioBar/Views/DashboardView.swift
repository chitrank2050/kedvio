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
          PageHeading(title: "Overview", subtitle: "Local results and connections.")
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
          let groups = ClientGroup.group(core.integrations)
          if !groups.isEmpty
            && groups.allSatisfy({ $0.configuredCount == 0 && !$0.needsReview && !$0.unavailable })
          {
            KedvioPanel {
              HStack(alignment: .center, spacing: 20) {
                VStack(alignment: .leading, spacing: 7) {
                  Text("Start with your coding tools").font(.system(size: 18, weight: .semibold))
                  Text(
                    "Choose a client, inspect its options and review the changes before you connect."
                  )
                  .font(.system(size: 12)).foregroundStyle(KedvioStyle.secondary)
                }.frame(maxWidth: .infinity, alignment: .leading)
                Button("Set up integrations") { showIntegrations(nil) }
                  .buttonStyle(KedvioPrimaryButtonStyle())
              }
            }
          }
          OverviewView(model: model)
          VStack(alignment: .leading, spacing: 12) {
            HStack {
              Text("Integrations").font(.headline)
              Spacer()
              Button("Manage") { showIntegrations(nil) }.buttonStyle(.borderless)
            }
            KedvioPanel(inset: 4) {
              VStack(spacing: 0) {
                let primary = groups.filter { ["claude", "codex", "opencode"].contains($0.client) }
                ForEach(primary) { group in
                  clientRow(group)
                  if group.id != primary.last?.id { Divider().padding(.leading, 56) }
                }
                let additional = groups.filter {
                  !["claude", "codex", "opencode"].contains($0.client)
                }
                if !additional.isEmpty {
                  Menu {
                    ForEach(additional) { group in
                      Button(group.title + " · " + group.summary) { showIntegrations(group.client) }
                    }
                  } label: {
                    HStack {
                      Text("More clients (\(additional.count))")
                      Spacer()
                    }.font(.system(size: 12)).padding(12)
                  }.menuStyle(.borderlessButton)
                }
              }
            }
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
  private func clientRow(_ group: ClientGroup) -> some View {
    Button {
      showIntegrations(group.client)
    } label: {
      HStack(spacing: 14) {
        ClientGlyph(client: group.client)
        Text(group.title).font(.system(size: 13, weight: .semibold))
        Spacer()
        Text(group.summary == "Not configured" ? "Set up" : group.summary)
          .font(.system(size: 12, weight: .medium))
          .foregroundStyle(
            group.needsReview || group.unavailable
              ? KedvioStyle.warning
              : group.configuredCount > 0 ? KedvioStyle.accent : KedvioStyle.secondary)
        Image(systemName: "chevron.right").font(.system(size: 10, weight: .medium))
          .foregroundStyle(KedvioStyle.secondary).accessibilityHidden(true)
      }.padding(.horizontal, 14).frame(minHeight: 56).contentShape(Rectangle())
    }.buttonStyle(.plain)
      .help(group.summary + ". Configuration does not confirm recent execution.")
      .accessibilityLabel(group.title + ", " + group.summary)
  }

}
