import SwiftUI

struct IntegrationsView: View {
  @ObservedObject var model: AppModel
  var focusedClient: String? = nil
  let requestID: UUID
  var body: some View {
    ScrollViewReader { proxy in
      ScrollView {
        PageContent {
          PageHeading(
            title: "Integrations", subtitle: "Choose a client to manage its tools and connections.")
          if let core = model.inspection.value {
            if model.inspection.isStale {
              InlineNotice(
                message: "Inspection is stale. Refresh before reviewing changes.",
                symbol: "exclamationmark.circle")
            }
            VStack(spacing: 12) {
              ForEach(ClientGroup.group(core.integrations)) { group in
                ClientIntegrationView(
                  model: model, group: group, core: core, focused: focusedClient == group.client,
                  requestID: requestID
                ).id(group.client)
              }
            }
            InlineNotice(
              message:
                "Every change opens a review first. Configuration verifies setup; it does not establish live activity. Measurement consent stays separate.",
              symbol: "lock.shield")
          } else {
            KedvioPanel {
              EmptyState(
                title: "Connect your core first",
                message:
                  "Use Settings to install the bundled core or select a trusted existing CLI. You can manage integrations without a workspace.",
                symbol: "point.3.connected.trianglepath.dotted")
            }
          }
        }
      }.onChange(of: requestID, initial: true) { _, _ in
        if let client = focusedClient { proxy.scrollTo(client, anchor: .top) }
      }
    }
  }
}

private struct ClientIntegrationView: View {
  @ObservedObject var model: AppModel
  let group: ClientGroup
  let core: CoreInspection
  let focused: Bool
  let requestID: UUID
  @StateObject private var disclosure = DisclosureState()
  var body: some View {
    KedvioPanel {
      DisclosureGroup(isExpanded: $disclosure.expanded) {
        VStack(alignment: .leading, spacing: 14) {
          if core.managementActions?.contains("setup-client") == true,
            ["claude", "codex", "opencode"].contains(group.client)
          {
            HStack(alignment: .top, spacing: 16) {
              VStack(alignment: .leading, spacing: 4) {
                Text("Catalog tools").font(.callout.weight(.semibold))
                Text("Install supported tools and review their downloads and configuration.")
                  .font(.caption).foregroundStyle(KedvioStyle.secondary)
              }.frame(maxWidth: .infinity, alignment: .leading)
              Button("Review setup…", action: reviewSetup).disabled(unavailable)
            }
          }
          ForEach(group.mechanisms) { integration in
            Divider()
            IntegrationMechanismView(
              model: model, integration: integration, unavailable: unavailable)
          }
        }.padding(.top, 16)
      } label: {
        HStack(spacing: 14) {
          ClientGlyph(client: group.client)
          VStack(alignment: .leading, spacing: 4) {
            Text(group.title).font(.headline)
            Text("Tools and connections").font(.caption).foregroundStyle(KedvioStyle.secondary)
          }
          Spacer(minLength: 12)
          StatusPill(
            title: group.summary,
            tone: group.needsReview || group.unavailable
              ? .warning : group.configuredCount > 0 ? .verified : .neutral)
        }.padding(.trailing, 8)
      }
    }.onChange(of: requestID, initial: true) { _, _ in
      if focused { disclosure.expanded = true }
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
          Button(actionLabel(action)) {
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
