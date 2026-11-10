import Foundation

/// Read-only reports use bounded subprocesses and never parse terminal prose.
struct CoreQueryService {
  let connection: CoreConnection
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
  private func query<T: Decodable>(_ kind: String, arguments: [String] = []) async throws -> T {
    try connection.validateLocation()
    var request = CLIRequest(
      executable: connection.executable,
      arguments: ["manage", "query", "--kind", kind, "--json"] + arguments, root: connection.root)
    request.home = connection.home
    request.deadline = 30
    request.stdoutLimit = 2 * 1024 * 1024
    request.acceptNonzeroExit = true
    let result = try await CLIProcessRunner().run(request)
    try Task.checkCancellation()
    return try CoreQueryDecoder.decode(
      T.self, data: result.stdout, kind: kind, connection: connection)
  }
}
