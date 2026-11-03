import Foundation

/// The only native gateway for reviewed mutations; configuration remains owned by Rust.
struct ManagementService {
  let connection: CoreConnection
  var home: URL? = nil
  var operationDeadline: TimeInterval = 600

  func plan(_ action: ManagementAction, client: String) async throws -> ManagementPreview {
    guard ["claude", "codex", "opencode"].contains(client) else {
      throw ManagementError.incompatible
    }
    let result = try await run(["plan", "--action", action.rawValue, "--client", client])
    let preview = try CoreDecoder.preview(result.stdout)
    guard preview.request.action == action, preview.request.client == client,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func apply(_ preview: ManagementPreview) async throws -> ManagementOperation {
    guard samePath(preview.root, connection.root),
      samePath(preview.executable, connection.executable),
      Date().timeIntervalSince1970 < Double(preview.expiresAt)
    else { throw ManagementError.expired }
    let deadline = Task {
      do {
        try await Task.sleep(nanoseconds: UInt64(operationDeadline * 1_000_000_000))
        _ = try await cancel(preview.id)
      } catch {}
    }
    defer { deadline.cancel() }
    do {
      return try await result("apply", id: preview.id, commit: true)
    } catch let error as CLIError {
      // The mutation runner has already waited for commit completion. Query the durable result.
      switch error {
      case .timeout, .cancelled, .outputLimit: return try await operation(preview.id)
      default: throw error
      }
    }
  }

  func operation(_ id: String) async throws -> ManagementOperation {
    try await result("operation", id: id)
  }

  func cancel(_ id: String) async throws -> ManagementOperation {
    try await result("cancel", id: id, commit: true)
  }

  private func result(_ command: String, id: String, commit: Bool = false) async throws
    -> ManagementOperation
  {
    guard id.utf8.count == 32,
      id.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) })
    else { throw ManagementError.incompatible }
    let reply = try await run([command, "--id", id], commit: commit)
    let result = try CoreDecoder.operation(reply.stdout)
    guard result.id == id else { throw ManagementError.mismatchedContext }
    return result
  }

  private func run(_ arguments: [String], commit: Bool = false) async throws -> CLIResult {
    var request = CLIRequest(
      executable: connection.executable, arguments: ["manage"] + arguments + ["--json"],
      root: connection.root, deadline: commit ? operationDeadline : 10)
    request.home = home
    request.acceptNonzeroExit = true
    request.finishCommit = commit
    return try await CLIProcessRunner().run(request)
  }

  private func samePath(_ path: String, _ expected: URL) -> Bool {
    let left = URL(fileURLWithPath: path).standardizedFileURL.resolvingSymlinksInPath()
    let right = expected.standardizedFileURL.resolvingSymlinksInPath()
    return left.path == right.path
  }
}
