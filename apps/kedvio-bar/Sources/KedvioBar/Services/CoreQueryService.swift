import Foundation

/// Explicit reports and task results use bounded subprocesses and typed responses.
struct CoreQueryService {
  let connection: CoreConnection
  /// Optional tighter application deadline; per-task maximums still apply.
  var timeout: TimeInterval? = nil
  func tools() async throws -> ToolsSnapshot {
    let result: ToolsSnapshot = try await query("tools")
    guard result.tools.count <= 64, Set(result.tools.map(\.id)).count == result.tools.count,
      result.tools.allSatisfy({ $0.installedVersions.count <= 64 && $0.clients.count <= 16 })
    else { throw ManagementError.incompatible }
    return result
  }
  func measurementSettings() async throws -> MeasurementSettingsSnapshot {
    let result: MeasurementSettingsSnapshot = try await query("measurement-settings")
    for client in [result.claude, result.codex] {
      guard client.history.map({ ["new", "existing"].contains($0) }) ?? true,
        client.sourceRoot.map({ $0.hasPrefix("/") && !$0.utf8.contains(0) }) ?? true
      else { throw ManagementError.incompatible }
      if let report = client.report {
        guard report.schema == 1, report.coveredRead <= report.coveredInput,
          client.error == nil
        else { throw ManagementError.incompatible }
      } else if client.error == nil {
        throw ManagementError.incompatible
      }
    }
    return result
  }
  func storage() async throws -> StorageSnapshot {
    let result: StorageSnapshot = try await query("storage")
    guard result.artifactCount <= 4096, !result.automaticCleanup else {
      throw ManagementError.incompatible
    }
    return result
  }
  func artifact(id: String) async throws -> ArtifactSnapshot {
    guard (8...64).contains(id.utf8.count),
      id.utf8.allSatisfy({
        (48...57).contains($0) || (65...70).contains($0) || (97...102).contains($0)
      })
    else { throw ManagementError.incompatible }
    let result: ArtifactSnapshot = try await query("artifact", arguments: ["--artifact-id", id])
    guard result.id.utf8.count == 64, result.id.hasPrefix(id.lowercased()),
      result.id.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
      result.byteCount == result.content.utf8.count, result.byteCount <= 1024 * 1024
    else { throw ManagementError.incompatible }
    return result
  }
  func outline(path: URL) async throws -> WorkspaceResult {
    try explicit(path)
    let result: WorkspaceResult = try await query("outline", arguments: ["--path", path.path])
    try validate(result, kind: "outline")
    return result
  }
  func map(workspace: URL, maxTokens: Int) async throws -> WorkspaceResult {
    try explicit(workspace)
    guard (1...262144).contains(maxTokens) else { throw ManagementError.incompatible }
    let result: WorkspaceResult = try await query(
      "map", arguments: ["--workspace", workspace.path, "--max-tokens", String(maxTokens)])
    try validate(result, kind: "map")
    return result
  }
  func learnedPreview(workspace: URL, target: URL, commitCount: Int) async throws
    -> LearnedPreviewSnapshot
  {
    try explicit(workspace)
    try explicit(target)
    guard (1...200).contains(commitCount) else { throw ManagementError.incompatible }
    let result: LearnedPreviewSnapshot = try await query(
      "learn-preview",
      arguments: [
        "--workspace", workspace.path, "--target", target.path, "--commit-count",
        String(commitCount),
      ])
    guard result.schema == 1, CoreDecoder.validID(result.snapshotId), result.rules.count <= 32,
      Set(result.rules.map(\.id)).count == result.rules.count,
      result.rules.allSatisfy({ CoreDecoder.validTool($0.id) && $0.ruleText.utf8.count <= 8192 }),
      result.warnings.count <= 32
    else { throw ManagementError.incompatible }
    return result
  }
  func benchmark() async throws -> BenchmarkSnapshot {
    let result: BenchmarkSnapshot = try await query("benchmark", deadline: 120)
    guard result.schema == 1, result.synthetic, !result.providerRequests, result.rows.count <= 64,
      Set(result.rows.map(\.name)).count == result.rows.count,
      result.rows.allSatisfy({ row in
        row.samples >= 0 && row.samples <= 1000 && !row.name.isEmpty
          && (row.unavailable != nil
            ? row.samples == 0 && row.p50Ms == nil && row.p95Ms == nil
            : row.samples > 0 && row.p50Ms.map({ $0.isFinite && $0 >= 0 }) == true
              && row.p95Ms.map({ $0.isFinite && $0 >= (row.p50Ms ?? 0) }) == true)
      })
    else { throw ManagementError.incompatible }
    return result
  }
  private func explicit(_ url: URL) throws {
    guard url.isFileURL, url.path.hasPrefix("/"), !url.path.utf8.contains(0) else {
      throw ManagementError.incompatible
    }
  }
  private func validate(_ result: WorkspaceResult, kind: String) throws {
    guard result.schema == 1, result.kind == kind, result.content.utf8.count <= 1024 * 1024,
      result.warnings.count <= 32
    else { throw ManagementError.incompatible }
  }
  private func query<T: Decodable>(
    _ kind: String, arguments: [String] = [], deadline: TimeInterval = 30
  ) async throws -> T {
    try connection.validateLocation()
    var request = CLIRequest(
      executable: connection.executable,
      arguments: ["manage", "query", "--kind", kind, "--json"] + arguments, root: connection.root)
    request.home = connection.home
    if let timeout, !timeout.isFinite || timeout <= 0 { throw ManagementError.incompatible }
    request.deadline = min(deadline, timeout ?? deadline)
    request.stdoutLimit = 2 * 1024 * 1024
    request.acceptNonzeroExit = true
    let result = try await CLIProcessRunner().run(request)
    try Task.checkCancellation()
    return try CoreQueryDecoder.decode(
      T.self, data: result.stdout, kind: kind, connection: connection)
  }
}
