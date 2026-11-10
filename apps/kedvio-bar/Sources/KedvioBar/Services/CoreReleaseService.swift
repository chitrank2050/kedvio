import Foundation

/// Release metadata is requested explicitly through a verified bootstrap engine.
struct CoreReleaseService {
  let engine: PackagedEngine
  let root: URL
  var home: URL? = nil

  func resolve() async throws -> CoreRelease {
    let engine = engine
    let executable = try await Task.detached { try engine.verifiedExecutable() }.value
    try Task.checkCancellation()
    var request = CLIRequest(
      executable: executable, arguments: ["manage", "release", "--json"], root: root)
    request.home = home
    request.deadline = 45
    request.stdoutLimit = 128 * 1024
    request.acceptNonzeroExit = true
    let reply = try await CLIProcessRunner().run(request)
    return try CoreRelease.decode(reply.stdout, root: root)
  }
}
