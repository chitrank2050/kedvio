import Foundation

enum ToolLifecycleAction: CaseIterable {
  case install, update, repair, rollback, remove
  var action: ManagementAction {
    switch self {
    case .install: return .installTool
    case .update: return .updateTool
    case .repair: return .repairTool
    case .rollback: return .rollbackTool
    case .remove: return .removeTool
    }
  }
}

/// Exhaustive native intents share one reviewed gateway; views never construct command strings.
enum NativeManagementRequest {
  case optimizer(client: String, enabled: Bool)
  case connectMcp(client: String, roots: [URL], artifacts: [String])
  case disconnectMcp(client: String)
  case setupClient(client: String, executable: URL?)
  case tool(ToolLifecycleAction, id: String, clients: [String], executable: URL?)
  case removeManaged(clients: [String])
  case installSeed(executable: URL, sha256: String)
  case installRelease(selectionID: String)
  case terminalLink(destination: URL)
  case measurement(MeasurementRequest)
  case learned(snapshotID: String, rules: [String])
  var action: ManagementAction {
    switch self {
    case .optimizer(_, let enabled): return enabled ? .enableOptimizer : .disableOptimizer
    case .connectMcp: return .connectMcp
    case .disconnectMcp: return .disconnectMcp
    case .setupClient: return .setupClient
    case .tool(let action, _, _, _): return action.action
    case .removeManaged: return .removeAllManaged
    case .installSeed: return .installCore
    case .installRelease: return .installRelease
    case .terminalLink: return .linkTerminal
    case .measurement(let request): return request.action
    case .learned: return .applyLearnedRules
    }
  }
  var client: String? {
    switch self {
    case .optimizer(let client, _), .connectMcp(let client, _, _),
      .disconnectMcp(let client), .setupClient(let client, _):
      return client
    default: return nil
    }
  }
}
