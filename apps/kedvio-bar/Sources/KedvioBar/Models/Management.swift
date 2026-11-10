import Foundation

enum ConfigurationState: String, Decodable {
  case notConfigured = "not_configured"
  case configured, drifted, unavailable
  var label: String {
    switch self {
    case .notConfigured: return "Not configured"
    case .configured: return "Configuration verified"
    case .drifted: return "Needs review"
    case .unavailable: return "Inspection unavailable"
    }
  }
}

enum CollectionState: String, Decodable {
  case notEnabled = "not_enabled"
  case enabled, disabled, unavailable
  var label: String { rawValue.replacingOccurrences(of: "_", with: " ") }
}

struct CoreIntegration: Decodable, Identifiable {
  var id: String { client + ":" + mechanism }
  let client: String
  let mechanism: String
  let status: ConfigurationState
  let enabled: Bool?
  let reason: String
  let activity: String?
  let supportedActions: [String]
  let reconfigurable: Bool?
  var title: String {
    switch client {
    case "claude": return "Claude Code"
    case "codex": return "Codex"
    case "opencode": return "OpenCode"
    case "vscode": return "VS Code"
    case "antigravity": return "Antigravity"
    default: return client
    }
  }
  var mechanismLabel: String {
    switch mechanism {
    case "output_hook": return "Bash output hook"
    case "managed_guidance": return "Managed agent guidance"
    case "output_plugin": return "Tool output plugin"
    case "scoped_mcp": return "Scoped read-only MCP server"
    default: return mechanism.replacingOccurrences(of: "_", with: " ")
    }
  }
}

struct CoreConsent: Decodable {
  let ordinary: CollectionState
  let claude: CollectionState
  let codex: CollectionState
}

struct CoreInspection: Decodable {
  let schema: Int
  let coreVersion: String
  let executable: String
  let root: String
  let managementSchema: Int?
  let managementActions: [String]?
  let operations: [ManagementOperation]?
  let cacheSchema: Int
  let integrations: [CoreIntegration]
  let consent: CoreConsent
  var managementAvailable: Bool { managementSchema == 1 }
}

enum ManagementAction: String, CaseIterable, Decodable {
  case installRelease = "install-release"
  case enableOptimizer = "enable-optimizer"
  case disableOptimizer = "disable-optimizer"
  case installCore = "install-core"
  case linkTerminal = "link-terminal"
  case setupClient = "setup-client"
  case connectMcp = "connect-mcp"
  case disconnectMcp = "disconnect-mcp"
  var title: String {
    switch self {
    case .enableOptimizer: return "Enable"
    case .disableOptimizer: return "Disable"
    case .installCore: return "Install engine"
    case .installRelease: return "Install CLI release"
    case .linkTerminal: return "Link terminal command"
    case .setupClient: return "Set up catalog tools"
    case .connectMcp: return "Connect MCP"
    case .disconnectMcp: return "Disconnect MCP"
    }
  }
}
struct ReviewedRequest: Decodable {
  let action: ManagementAction
  let client: String?
  let clientExecutable: String?
  let seed: String?
  let expectedSha256: String?
  let selectionId: String?
  let destination: String?
  let workspaceRoots: [String]?
  let artifactIds: [String]?
}
struct ManagementEffect: Decodable {
  let path: String
  let change: String
  let network: Bool
}
struct ManagementPreview: Decodable, Identifiable {
  let schema: Int
  let id: String
  let expiresAt: UInt64
  let root: String
  let executable: String
  let request: ReviewedRequest
  let effects: [ManagementEffect]
}
struct ManagementOperation: Decodable {
  let schema: Int
  let id: String
  let phase: String?
  let status: String
  let committed: [String]
  let message: String?
  var terminal: Bool { ["completed", "cancelled", "partial", "failed"].contains(status) }
}
struct ManagementFailure: Decodable {
  struct Detail: Decodable {
    let code: String
    let message: String
  }
  let schema: Int
  let error: Detail
}

enum ManagementError: Error, LocalizedError {
  case incompatible, mismatchedContext, expired
  case backend(String)
  var errorDescription: String? {
    switch self {
    case .incompatible:
      return
        "This core does not provide a compatible management contract. Choose a compatible Kedvio installation."
    case .mismatchedContext:
      return
        "The selected installation or state root differs from this review. Generate a new plan."
    case .expired: return "This review has expired. Generate a new plan."
    case .backend(let code):
      switch code {
      case "release_unavailable":
        return
          "The official release is unavailable. Retry, choose an existing CLI, or explicitly install the bundled version."
      case "invalid_release":
        return "The release could not be verified. Your previous CLI is preserved."
      case "missing_prerequisite":
        return "Choose the trusted installed client CLI before reviewing native plugin setup."
      case "stale_plan": return "Configuration changed after the preview. Review a new plan."
      case "busy": return "Another Kedvio operation is changing this state. Wait, then refresh."
      case "expired_plan": return "This review has expired. Generate a new plan."
      case "unsafe_path":
        return
          "Kedvio could not verify ownership or a path boundary. Inspect the selected installation."
      case "invalid_plan": return "The core could not validate this plan. Generate a new plan."
      case "recovery_required":
        return
          "A previous operation stopped without verification. Inspect its result before making more changes."
      default:
        return
          "The core could not complete this operation. Inspect the selected installation and refresh."
      }
    }
  }
}

enum CoreDecoder {
  private static var decoder: JSONDecoder {
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    return decoder
  }
  static func inspection(_ data: Data) throws -> CoreInspection {
    let value = try decoder.decode(CoreInspection.self, from: data)
    guard value.schema == 1, value.cacheSchema == 1,
      value.managementSchema == nil || value.managementSchema == 1,
      value.executable.hasPrefix("/"), value.root.hasPrefix("/"), !value.coreVersion.isEmpty,
      Set(value.integrations.map(\.id)).count == value.integrations.count,
      value.operations?.allSatisfy({
        $0.schema == 1 && validID($0.id)
          && [
            "pending", "running", "completed", "cancelled", "partial", "failed",
            "cancellation_requested",
          ].contains($0.status)
      }) ?? true
    else { throw ManagementError.incompatible }
    return value
  }
  static func preview(_ data: Data) throws -> ManagementPreview {
    try failure(data)
    let value = try decoder.decode(ManagementPreview.self, from: data)
    guard value.schema == 1, validID(value.id), value.root.hasPrefix("/"),
      value.executable.hasPrefix("/"),
      !value.effects.isEmpty, value.effects.allSatisfy({ $0.path.hasPrefix("/") }),
      value.request.action == .installCore || value.request.action == .linkTerminal
        || (value.request.action == .installRelease && validID(value.request.selectionId ?? ""))
        || ["claude", "codex", "opencode", "vscode", "antigravity"].contains(
          value.request.client ?? "")
    else { throw ManagementError.incompatible }
    return value
  }
  static func operation(_ data: Data) throws -> ManagementOperation {
    try failure(data)
    let value = try decoder.decode(ManagementOperation.self, from: data)
    guard value.schema == 1, validID(value.id),
      [
        "pending", "running", "completed", "cancelled", "partial", "failed",
        "cancellation_requested",
      ].contains(value.status)
    else { throw ManagementError.incompatible }
    return value
  }
  static func failure(_ data: Data) throws {
    if let value = try? decoder.decode(ManagementFailure.self, from: data) {
      guard value.schema == 1 else { throw ManagementError.incompatible }
      throw ManagementError.backend(value.error.code)
    }
  }
  static func validID(_ value: String) -> Bool {
    value.utf8.count == 32
      && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
  }
}
