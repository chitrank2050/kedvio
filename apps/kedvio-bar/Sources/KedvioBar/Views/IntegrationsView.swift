import SwiftUI

private final class ClientSelectionState: ObservableObject {
  @Published var client: String?
}

struct IntegrationsView: View {
  @ObservedObject var model: AppModel
  var focusedClient: String? = nil
  let requestID: UUID
  @StateObject private var selection = ClientSelectionState()
  var body: some View {
    ScrollView {
      PageContent {
        PageHeading(
          title: "Integrations", subtitle: "Choose a client to manage its tools and connections.")
        if let core = model.inspection.value {
          let groups = ClientGroup.group(core.integrations)
          let selected =
            groups.contains(where: { $0.client == selection.client })
            ? selection.client : groups.first?.client
          if model.inspection.isStale {
            InlineNotice(
              message: "Inspection is stale. Refresh before reviewing changes.",
              symbol: "exclamationmark.circle")
          }
          clientTabs(groups, selected: selected)
          // Retain each client's unfinished grant editor without exposing hidden controls to focus or accessibility.
          VStack(spacing: 0) {
            ForEach(groups) { group in
              ClientIntegrationView(model: model, group: group, core: core)
                .frame(height: selected == group.client ? nil : 0).clipped()
                .opacity(selected == group.client ? 1 : 0)
                .allowsHitTesting(selected == group.client).disabled(selected != group.client)
                .accessibilityHidden(selected != group.client)
            }
          }
          InlineNotice(
            message:
              "Every change opens a review. Configuration verifies setup, not recent execution. Measurement consent stays separate.",
            symbol: "lock.shield")
        } else {
          KedvioPanel {
            EmptyState(
              title: "Connect your core first",
              message:
                "Use Settings to install the bundled core or select an existing CLI. No workspace is needed.",
              symbol: "point.3.connected.trianglepath.dotted")
          }
        }
      }
    }.onChange(of: requestID, initial: true) { _, _ in
      if let client = focusedClient { selection.client = client }
    }
  }
  private func clientTabs(_ groups: [ClientGroup], selected: String?) -> some View {
    HStack(spacing: 6) {
      ForEach(groups.filter { ["claude", "codex", "opencode"].contains($0.client) }) { group in
        Button {
          selection.client = group.client
        } label: {
          Text(group.title).font(
            .system(size: 13, weight: selected == group.client ? .semibold : .medium)
          )
          .padding(.horizontal, 12).padding(.vertical, 8)
          .foregroundStyle(selected == group.client ? KedvioStyle.ink : KedvioStyle.secondary)
          .background(
            selected == group.client ? KedvioStyle.selected : Color.clear,
            in: RoundedRectangle(cornerRadius: 8))
        }.buttonStyle(.plain).accessibilityAddTraits(selected == group.client ? [.isSelected] : [])
      }
      let additional = groups.filter { !["claude", "codex", "opencode"].contains($0.client) }
      if !additional.isEmpty {
        Menu(additional.first(where: { $0.client == selected })?.title ?? "More clients") {
          ForEach(additional) { group in
            Button(group.title) { selection.client = group.client }
          }
        }.menuStyle(.borderlessButton).fixedSize()
      }
      Spacer(minLength: 0)
    }
  }
}

struct ClientIntegrationView: View {
  @ObservedObject var model: AppModel
  let group: ClientGroup
  let core: CoreInspection
  var showHeading = true
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      if showHeading {
        HStack(spacing: 12) {
          ClientGlyph(client: group.client)
          VStack(alignment: .leading, spacing: 4) {
            Text(group.title).font(.system(size: 18, weight: .semibold))
            Text("Tools and workspace access").font(.caption).foregroundStyle(KedvioStyle.secondary)
          }
          Spacer()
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
            HStack(alignment: .top, spacing: 16) {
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
