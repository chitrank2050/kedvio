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
  private func query<T: Decodable>(_ kind: String) async throws -> T {
    try connection.validateLocation()
    var request = CLIRequest(
      executable: connection.executable,
      arguments: ["manage", "query", "--kind", kind, "--json"], root: connection.root)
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
