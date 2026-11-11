import Foundation

/// Explicit user intent for independently reviewed measurement and storage controls.
enum MeasurementRequest: Equatable {
  case recording(Bool)
  case enable(client: String, source: URL, history: String)
  case disable(client: String)
  case refresh(client: String, source: URL)
  case reset(target: String, includeRTK: Bool)
  case prune(before: String)
  case artifacts(days: UInt64, maxMb: UInt64)

  var action: ManagementAction {
    switch self {
    case .recording: return .setOutputRecording
    case .enable: return .enableTranscriptAccounting
    case .disable: return .disableTranscriptAccounting
    case .refresh: return .refreshTranscriptAccounting
    case .reset: return .resetMeasurements
    case .prune: return .pruneMeasurements
    case .artifacts: return .pruneArtifacts
    }
  }
  func arguments() throws -> [String] {
    var result = ["plan", "--action", action.rawValue]
    func provider(_ client: String) throws {
      guard ["claude", "codex"].contains(client) else { throw ManagementError.incompatible }
    }
    func source(_ url: URL) throws {
      guard url.isFileURL, url.path.hasPrefix("/"), !url.path.utf8.contains(0) else {
        throw ManagementError.incompatible
      }
    }
    switch self {
    case .recording(let enabled): result += ["--enabled", enabled ? "true" : "false"]
    case .enable(let client, let root, let history):
      try provider(client)
      try source(root)
      guard ["new", "existing"].contains(history) else { throw ManagementError.incompatible }
      result += ["--client", client, "--source-root", root.path, "--history", history]
    case .disable(let client):
      try provider(client)
      result += ["--client", client]
    case .refresh(let client, let root):
      try provider(client)
      try source(root)
      result += ["--client", client, "--source-root", root.path]
    case .reset(let target, let includeRTK):
      guard ["output", "claude", "codex"].contains(target), !includeRTK || target == "output"
      else { throw ManagementError.incompatible }
      result += ["--target", target]
      if includeRTK { result += ["--include-rtk"] }
    case .prune(let before):
      guard !before.isEmpty, before.utf8.count <= 64 else { throw ManagementError.incompatible }
      result += ["--before", before]
    case .artifacts(let days, let maxMb):
      guard days <= UInt64.max / 86400, maxMb <= UInt64.max / (1024 * 1024) else {
        throw ManagementError.incompatible
      }
      result += ["--days", String(days), "--max-mb", String(maxMb)]
    }
    return result
  }
  static func from(_ request: ReviewedRequest) -> Self? {
    guard request.snapshotId == nil, request.ruleIds == nil, request.clientExecutable == nil,
      request.seed == nil, request.expectedSha256 == nil,
      request.selectionId == nil, request.destination == nil, request.workspaceRoots == nil,
      request.artifactIds == nil, request.toolId == nil, request.clients == nil
    else { return nil }
    var fields = Set<String>()
    if request.client != nil { fields.insert("client") }
    if request.enabled != nil { fields.insert("enabled") }
    if request.sourceRoot != nil { fields.insert("source") }
    if request.history != nil { fields.insert("history") }
    if request.target != nil { fields.insert("target") }
    if request.includeRtk != nil { fields.insert("rtk") }
    if request.before != nil { fields.insert("before") }
    if request.days != nil { fields.insert("days") }
    if request.maxMb != nil { fields.insert("maxMb") }
    let value: Self
    switch request.action {
    case .setOutputRecording:
      guard fields == ["enabled"], let enabled = request.enabled else { return nil }
      value = .recording(enabled)
    case .enableTranscriptAccounting:
      guard fields == ["client", "source", "history"], let client = request.client,
        let source = request.sourceRoot, source.hasPrefix("/"), let history = request.history
      else { return nil }
      value = .enable(client: client, source: URL(fileURLWithPath: source), history: history)
    case .disableTranscriptAccounting:
      guard fields == ["client"], let client = request.client else { return nil }
      value = .disable(client: client)
    case .refreshTranscriptAccounting:
      guard fields == ["client", "source"], let client = request.client,
        let source = request.sourceRoot, source.hasPrefix("/")
      else { return nil }
      value = .refresh(client: client, source: URL(fileURLWithPath: source))
    case .resetMeasurements:
      guard fields == ["target", "rtk"], let target = request.target,
        let includeRTK = request.includeRtk
      else { return nil }
      value = .reset(target: target, includeRTK: includeRTK)
    case .pruneMeasurements:
      guard fields == ["before"], let before = request.before else { return nil }
      value = .prune(before: before)
    case .pruneArtifacts:
      guard fields == ["days", "maxMb"], let days = request.days, let maxMb = request.maxMb
      else { return nil }
      value = .artifacts(days: days, maxMb: maxMb)
    default: return nil
    }
    guard (try? value.arguments()) != nil else { return nil }
    return value
  }
}
extension ManagementAction {
  var isMeasurementAction: Bool {
    [
      .setOutputRecording, .enableTranscriptAccounting, .disableTranscriptAccounting,
      .refreshTranscriptAccounting, .resetMeasurements, .pruneMeasurements, .pruneArtifacts,
    ].contains(self)
  }
}
