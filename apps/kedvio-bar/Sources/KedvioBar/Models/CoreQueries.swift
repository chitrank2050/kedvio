import Foundation

struct ToolsSnapshot: Decodable {
  let tools: [ToolSnapshot]
}

struct ToolSnapshot: Decodable, Identifiable {
  let id: String
  let name: String
  let catalogVersion: String
  let kind: String
  let currentVersion: String?
  let installedVersions: [String]
  let retainedVersions: [String]
  let ownership: String
  let clients: [ToolClientSnapshot]
  let supportedActions: [String]
  let unavailableActions: [String: String]
  let requiresClientExecutable: Bool
}

struct ToolClientSnapshot: Decodable {
  let client: String
  let status: String
  var statusLabel: String {
    switch status {
    case "configured": return "Configuration verified"
    case "recorded": return "Installation recorded"
    case "not-configured": return "Not configured"
    case "unmanaged": return "Managed externally"
    case "drifted": return "Needs review"
    default: return "Inspection unavailable"
    }
  }
}

/// Results are accepted only for the selected executable, state and requested report kind.
enum CoreQueryDecoder {
  private struct Envelope<T: Decodable>: Decodable {
    let schema: Int
    let kind: String
    let executable: String
    let root: String
    let data: T
  }
  static func decode<T: Decodable>(
    _ type: T.Type, data: Data, kind: String, connection: CoreConnection
  ) throws -> T {
    guard data.count <= 2 * 1024 * 1024 else { throw ManagementError.incompatible }
    try CoreDecoder.failure(data)
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    let value = try decoder.decode(Envelope<T>.self, from: data)
    guard value.schema == 1, value.kind == kind else { throw ManagementError.incompatible }
    func matches(_ path: String, _ selected: URL) -> Bool {
      path.hasPrefix("/") && !path.utf8.contains(0)
        && URL(fileURLWithPath: path).standardizedFileURL.resolvingSymlinksInPath()
          == selected.standardizedFileURL.resolvingSymlinksInPath()
    }
    guard matches(value.executable, connection.executable), matches(value.root, connection.root)
    else { throw ManagementError.mismatchedContext }
    return value.data
  }
}

struct MeasurementSettingsSnapshot: Decodable {
  let outputRecording: Bool
  let rtkResetAvailable: Bool
  let rtkResetUnavailableReason: String?
  let claude: TranscriptSettingsSnapshot
  let codex: TranscriptSettingsSnapshot
}
struct TranscriptSettingsSnapshot: Decodable {
  let report: MeasurementObservation?
  let sourceRoot: String?
  let history: String?
  let error: String?
}
struct MeasurementObservation: Decodable {
  let schema: Int
  let enabled: Bool
  let accepted: UInt64
  let conflicts: UInt64
  let counts: Counts
  let coveredInput: UInt64
  let coveredRead: UInt64
  let coverage: Coverage
  let consentAt: String?
  let refreshedAt: String?
}
struct StorageSnapshot: Decodable {
  let artifactCount: UInt64
  let artifactBytes: UInt64
  let defaultRetentionDays: UInt64
  let defaultMaxMb: UInt64
  let automaticCleanup: Bool
}
struct ArtifactSnapshot: Decodable {
  let id: String
  let byteCount: Int
  let content: String
}
