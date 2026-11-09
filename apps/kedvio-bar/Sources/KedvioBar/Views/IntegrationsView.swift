import SwiftUI

struct ClientIntegrationView: View {
  @ObservedObject var model: AppModel
  let group: ClientGroup
  let core: CoreInspection
  var showHeading = true
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      if showHeading {
        VStack(alignment: .leading, spacing: 10) {
          HStack(spacing: 12) {
            ClientGlyph(client: group.client)
            VStack(alignment: .leading, spacing: 4) {
              Text(group.title).font(.system(size: 18, weight: .semibold))
              Text("Tools and workspace access").font(.caption).foregroundStyle(KedvioStyle.secondary)
            }
            Spacer()
          }
          StatusPill(
            title: group.summary,
            tone: group.needsReview || group.unavailable
              ? .warning : group.configuredCount > 0 ? .verified : .neutral)
        }
      }
      KedvioPanel {
        VStack(alignment: .leading, spacing: 16) {
          if core.managementActions?.contains("setup-client") == true,
            ["claude", "codex", "opencode"].contains(group.client)
          {
            VStack(alignment: .leading, spacing: 12) {
              VStack(alignment: .leading, spacing: 4) {
                Text("Recommended tools").font(.callout.weight(.semibold))
                Text("Install supported tools and review downloads first.").font(.caption)
                  .foregroundStyle(KedvioStyle.secondary)
              }.frame(maxWidth: .infinity, alignment: .leading)
              Button("Review setup…", action: reviewSetup).disabled(unavailable)
            }
            Divider()
          }
          ForEach(group.mechanisms) { integration in
            IntegrationMechanismView(
              model: model, integration: integration, unavailable: unavailable)
            if integration.id != group.mechanisms.last?.id { Divider() }
          }
        }
      }
    }
  }
  private var unavailable: Bool {
    model.busy || model.inspection.isStale || !core.managementAvailable
  }
  private func reviewSetup() {
    if group.client == "opencode" {
      model.reviewIntegration(.setupClient, client: group.client)
    } else {
      let panel = NSOpenPanel()
      panel.canChooseDirectories = false
      panel.canChooseFiles = true
      panel.allowsMultipleSelection = false
      panel.message =
        "Select the trusted installed client command for plugin setup. Changes are reviewed before anything executes."
      if panel.runModal() == .OK, let executable = panel.url {
        model.reviewIntegration(.setupClient, client: group.client, clientExecutable: executable)
      }
    }
  }
}

private struct IntegrationMechanismView: View {
  @ObservedObject var model: AppModel
  let integration: CoreIntegration
  let unavailable: Bool
  @StateObject private var connectionEditor = DisclosureState()
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  private func actionLabel(_ action: ManagementAction) -> String {
    switch action {
    case .connectMcp: return "Edit access…"
    case .disconnectMcp: return "Review disconnection…"
    case .enableOptimizer: return "Review enable…"
    case .disableOptimizer: return "Review disable…"
    default: return "Review setup…"
    }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      ViewThatFits(in: .horizontal) {
        HStack(alignment: .top, spacing: 16) {
          VStack(alignment: .leading, spacing: 6) {
            mechanismHeading
            Text(integration.reason).font(.callout).foregroundStyle(KedvioStyle.secondary)
              .textSelection(
                .enabled)
            if let enabled = integration.enabled, integration.mechanism != "scoped_mcp" {
              Text("Shared optimization setting: \(enabled ? "on" : "off")").font(.caption)
                .foregroundStyle(KedvioStyle.secondary)
            }
          }.frame(maxWidth: .infinity, alignment: .leading)
          VStack(alignment: .trailing, spacing: 10) {
            StatusPill(title: integration.status.label, tone: integration.status.tone)
            actions
          }.fixedSize(horizontal: true, vertical: false)
        }
        VStack(alignment: .leading, spacing: 10) {
          mechanismHeading
          StatusPill(title: integration.status.label, tone: integration.status.tone)
          Text(integration.reason).font(.callout).foregroundStyle(KedvioStyle.secondary)
            .textSelection(
              .enabled)
          if let enabled = integration.enabled, integration.mechanism != "scoped_mcp" {
            Text("Shared optimization setting: \(enabled ? "on" : "off")").font(.caption)
              .foregroundStyle(KedvioStyle.secondary)
          }
          actions
        }
      }
      if connectionEditor.expanded {
        McpGrantView(model: model, client: integration.client, unavailable: unavailable)
      }
    }
  }
  private var mechanismHeading: some View {
    Text(
      integration.mechanism == "scoped_mcp" ? "Workspace tools · MCP" : integration.mechanismLabel
    )
    .font(.callout.weight(.semibold))
  }
  private var actions: some View {
    HStack {
      ForEach(ManagementAction.allCases, id: \.rawValue) { action in
        if integration.supportedActions.contains(action.rawValue) {
          Button(
            action == .connectMcp && connectionEditor.expanded
              ? "Cancel editing" : actionLabel(action)
          ) {
            if action == .connectMcp {
              withAnimation(reduceMotion ? nil : .spring(response: 0.28, dampingFraction: 1)) {
                connectionEditor.expanded.toggle()
              }
            } else {
              model.reviewIntegration(action, client: integration.client)
            }
          }.disabled(unavailable)
        }
      }
    }
  }

}
