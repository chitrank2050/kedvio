import Foundation

struct SetupCapability: Identifiable {
  let id: String
  let title: String
  let detail: String
  let configured: Bool
  let available: Bool
  let requiresClientExecutable: Bool
  let toolID: String?
  var symbol: String {
    id == "optimizer"
      ? "line.3.horizontal.decrease" : id == "workspace_mcp" ? "folder" : "wrench.and.screwdriver"
  }

  static func options(client: String, core: CoreInspection?, tools: ToolsSnapshot?) -> [Self] {
    guard let core else { return [] }
    let mechanisms = core.integrations.filter { $0.client == client }
    var result: [Self] = []
    if let optimizer = mechanisms.first(where: { $0.mechanism != "scoped_mcp" }) {
      result.append(
        Self(
          id: "optimizer", title: "Output optimization (experimental)", detail: optimizer.reason,
          configured: optimizer.status == .configured,
          available: optimizer.status != .configured
            && optimizer.supportedActions.contains("enable-optimizer"),
          requiresClientExecutable: false, toolID: nil))
    }
    if let mcp = mechanisms.first(where: { $0.mechanism == "scoped_mcp" }) {
      result.append(
        Self(
          id: "workspace_mcp", title: "Workspace tools",
          detail:
            "Read-only outline, pack, map and artifact access through MCP. Choose explicit workspace folders.",
          configured: mcp.status == .configured,
          available: mcp.status != .configured && mcp.supportedActions.contains("connect-mcp"),
          requiresClientExecutable: false, toolID: nil))
    }
    for tool in tools?.tools ?? [] where tool.clients.contains(where: { $0.client == client }) {
      let status = tool.clients.first(where: { $0.client == client })?.status
      let configured = ["configured", "recorded"].contains(status ?? "")
      result.append(
        Self(
          id: "tool:" + tool.id, title: tool.name,
          detail: configured
            ? "A prior installation is recorded. Live tool activity and native plugin state have not been inspected."
            : tool.requiresClientExecutable
              ? "Installed through your selected client CLI. Its native store can partially complete."
              : "Catalog version \(tool.catalogVersion); exact effects and network access are listed in review.",
          configured: configured,
          available: !configured && tool.supportedActions.contains("install-tool"),
          requiresClientExecutable: tool.requiresClientExecutable, toolID: tool.id))
    }
    return result
  }
  func request(client: String, roots: [URL], artifacts: String, executable: String)
    -> NativeManagementRequest?
  {
    guard available else { return nil }
    if id == "optimizer" { return .optimizer(client: client, enabled: true) }
    if id == "workspace_mcp" {
      guard (1...8).contains(roots.count) else { return nil }
      return .connectMcp(
        client: client, roots: roots,
        artifacts: artifacts.split(whereSeparator: { $0.isWhitespace || $0 == "," }).map(
          String.init))
    }
    guard let toolID,
      !requiresClientExecutable || (executable.hasPrefix("/") && !executable.utf8.contains(0))
    else { return nil }
    return .tool(
      .install, id: toolID, clients: [client],
      executable: requiresClientExecutable ? URL(fileURLWithPath: executable) : nil)
  }
}
