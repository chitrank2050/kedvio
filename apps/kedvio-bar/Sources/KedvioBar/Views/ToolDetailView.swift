import SwiftUI

struct ToolDetailView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var tools: ToolsCoordinator
  let tool: ToolSnapshot
  @ObservedObject private var draft: ToolActionDraft
  init(model: AppModel, tools: ToolsCoordinator, tool: ToolSnapshot) {
    self.model = model
    self.tools = tools
    self.tool = tool
    self.draft = tools.draft(for: tool.id)
  }
  private var clients: Set<String> { draft.clients }
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      PageHeading(
        title: tool.name, subtitle: "Changes use the selected CLI's catalog and ownership receipts."
      )
      HStack {
        Text("Catalog recipe \(tool.catalogVersion)").foregroundStyle(KedvioStyle.secondary)
        Spacer()
        Text(tool.ownership.capitalized).font(KedvioTypography.caption)
      }
      if let version = tool.currentVersion {
        Text("Recorded current version · \(version)")
      } else if tool.requiresClientExecutable {
        Text("The native client manages the actual plugin version.").foregroundStyle(
          KedvioStyle.secondary)
      }
      Text("Affected clients").font(KedvioTypography.section)
      ForEach(tool.clients, id: \.client) { client in
        Toggle(
          isOn: Binding(
            get: { clients.contains(client.client) },
            set: { enabled in
              if enabled {
                draft.clients.insert(client.client)
              } else {
                draft.clients.remove(client.client)
              }
            })
        ) {
          HStack {
            Text(client.client == "claude" ? "Claude Code" : client.client.capitalized)
            Spacer()
            Text(client.statusLabel).foregroundStyle(KedvioStyle.secondary)
          }
        }.toggleStyle(.checkbox)
      }
      if tool.requiresClientExecutable {
        if clients.count == 1, let client = clients.first {
          ClientExecutablePicker(client: client, tools: tools)
        } else {
          InlineNotice(
            message:
              "Native plugin changes require exactly one client and its explicit trusted CLI entrypoint."
          )
        }
      }
      Text("Review a change").font(KedvioTypography.section)
      ForEach(ToolLifecycleAction.allCases, id: \.action.rawValue) { action in
        if tool.supportedActions.contains(action.action.rawValue) {
          Button(action.action.title + "…") {
            let selected = clients.sorted()
            let executable =
              tool.requiresClientExecutable
              ? selected.first.flatMap { tools.clientExecutables[$0] }.map {
                URL(fileURLWithPath: $0)
              } : nil
            model.reviewRequest(
              .tool(action, id: tool.id, clients: selected, executable: executable))
          }.disabled(!canReview)
        } else if let reason = tool.unavailableActions[action.action.rawValue] {
          HStack(alignment: .top) {
            Text(action.action.title).font(KedvioTypography.bodyEmphasis)
            Spacer()
            Text(reason).font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          }
        }
      }
      if !tool.retainedVersions.isEmpty {
        DisclosureGroup("Retained recipe versions") {
          Text(tool.retainedVersions.joined(separator: ", ")).textSelection(.enabled)
        }
      }
      Text(
        "Shared Update and Roll back require every recorded client. Removal preserves unrelated clients, measurements and source data."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
    }.disabled(model.busy || tools.stale || model.inspection.isStale)
      .onAppear {
        if clients.isEmpty {
          draft.clients = Set(
            tool.clients.filter { ["configured", "recorded", "drifted"].contains($0.status) }.map(
              \.client))
        }
      }
  }
  private var canReview: Bool {
    guard !clients.isEmpty else { return false }
    if !tool.requiresClientExecutable { return true }
    guard clients.count == 1, let client = clients.first,
      let executable = tools.clientExecutables[client]
    else { return false }
    return executable.hasPrefix("/") && !executable.utf8.contains(0)
  }
}
