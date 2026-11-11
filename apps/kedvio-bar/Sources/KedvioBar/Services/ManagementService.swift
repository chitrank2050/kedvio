import Foundation

/// The only native gateway for reviewed mutations; configuration remains owned by Rust.
struct ManagementService {
  let connection: CoreConnection
  var home: URL? = nil
  var bootstrapEngine: PackagedEngine? = nil
  var operationDeadline: TimeInterval = 600

  func plan(_ request: NativeManagementRequest) async throws -> ManagementPreview {
    switch request {
    case .optimizer(let client, let enabled):
      return try await plan(enabled ? .enableOptimizer : .disableOptimizer, client: client)
    case .connectMcp(let client, let roots, let artifacts):
      return try await plan(.connectMcp, client: client, roots: roots, artifactIds: artifacts)
    case .disconnectMcp(let client): return try await plan(.disconnectMcp, client: client)
    case .setupClient(let client, let executable):
      return try await plan(.setupClient, client: client, clientExecutable: executable)
    case .tool(let action, let id, let clients, let executable):
      return try await planTool(
        action.action, toolID: id, clients: clients, clientExecutable: executable)
    case .removeManaged(let clients): return try await planManagedRemoval(clients: clients)
    case .installSeed(let executable, let sha256):
      return try await planInstallation(seed: executable, sha256: sha256)
    case .installRelease(let id): return try await planReleaseInstallation(selectionID: id)
    case .terminalLink(let destination): return try await planTerminalLink(destination: destination)
    case .measurement(let request): return try await planMeasurement(request)
    case .learned(let snapshotID, let rules):
      return try await planLearnedRules(snapshotID: snapshotID, ruleIDs: rules)
    }
  }

  func planLearnedRules(snapshotID: String, ruleIDs: [String]) async throws -> ManagementPreview {
    guard CoreDecoder.validID(snapshotID), !ruleIDs.isEmpty, ruleIDs.count <= 32,
      Set(ruleIDs).count == ruleIDs.count, ruleIDs.allSatisfy(CoreDecoder.validTool)
    else { throw ManagementError.incompatible }
    try connection.validateLocation()
    var arguments = [
      "plan", "--action", ManagementAction.applyLearnedRules.rawValue, "--snapshot-id", snapshotID,
    ]
    for id in ruleIDs { arguments += ["--rule-id", id] }
    let result = try await run(arguments)
    let preview = try CoreDecoder.preview(result.stdout)
    guard preview.request.action == .applyLearnedRules, preview.request.snapshotId == snapshotID,
      preview.request.ruleIds == ruleIDs,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func planMeasurement(_ request: MeasurementRequest) async throws -> ManagementPreview {
    try connection.validateLocation()
    let result = try await run(request.arguments())
    let preview = try CoreDecoder.preview(result.stdout)
    guard MeasurementRequest.from(preview.request) == request,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func planManagedRemoval(clients: [String]) async throws -> ManagementPreview {
    guard !clients.isEmpty, clients.count <= 5, Set(clients).count == clients.count,
      clients.allSatisfy({ ["claude", "codex", "opencode", "vscode", "antigravity"].contains($0) })
    else { throw ManagementError.incompatible }
    try connection.validateLocation()
    var arguments = ["plan", "--action", ManagementAction.removeAllManaged.rawValue]
    for client in clients { arguments += ["--managed-client", client] }
    let result = try await run(arguments)
    let preview = try CoreDecoder.preview(result.stdout)
    guard preview.request.action == .removeAllManaged, preview.request.clients == clients,
      preview.request.client == nil, preview.request.toolId == nil,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func planTool(
    _ action: ManagementAction, toolID: String, clients: [String], clientExecutable: URL? = nil
  ) async throws -> ManagementPreview {
    guard action.isToolAction, CoreDecoder.validTool(toolID), !clients.isEmpty, clients.count <= 3,
      Set(clients).count == clients.count,
      clients.allSatisfy({ ["claude", "codex", "opencode"].contains($0) })
    else { throw ManagementError.incompatible }
    try connection.validateLocation()
    var arguments = ["plan", "--action", action.rawValue, "--tool-id", toolID]
    for client in clients { arguments += ["--managed-client", client] }
    if let clientExecutable { arguments += ["--client-executable", clientExecutable.path] }
    let result = try await run(arguments)
    let preview = try CoreDecoder.preview(result.stdout)
    guard preview.request.action == action, preview.request.toolId == toolID,
      preview.request.clients == clients, preview.request.client == nil,
      preview.request.clientExecutable == clientExecutable?.path,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func plan(
    _ action: ManagementAction, client: String, roots: [URL] = [], artifactIds: [String] = [],
    clientExecutable: URL? = nil
  ) async throws -> ManagementPreview {
    guard ["claude", "codex", "opencode", "vscode", "antigravity"].contains(client) else {
      throw ManagementError.incompatible
    }
    var arguments = ["plan", "--action", action.rawValue, "--client", client]
    if let clientExecutable {
      guard action == .setupClient else { throw ManagementError.incompatible }
      arguments += ["--client-executable", clientExecutable.path]
    }
    if action == .connectMcp {
      guard !roots.isEmpty, roots.count <= 8 else { throw ManagementError.incompatible }
      for root in roots { arguments += ["--workspace-root", root.path] }
      for id in artifactIds { arguments += ["--artifact-id", id] }
    } else if !roots.isEmpty || !artifactIds.isEmpty {
      throw ManagementError.incompatible
    }
    let result = try await run(arguments)
    let preview = try CoreDecoder.preview(result.stdout)
    guard preview.request.action == action, preview.request.client == client,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    if action == .setupClient && preview.request.clientExecutable != clientExecutable?.path {
      throw ManagementError.mismatchedContext
    }
    if action == .connectMcp {
      guard preview.request.workspaceRoots == roots.map(\.path),
        preview.request.artifactIds == artifactIds
      else { throw ManagementError.mismatchedContext }
    }
    return preview
  }

  func planTerminalLink(destination: URL) async throws -> ManagementPreview {
    let reply = try await run([
      "plan", "--action", "link-terminal", "--destination", destination.path,
    ])
    let preview = try CoreDecoder.preview(reply.stdout)
    guard preview.request.action == .linkTerminal, preview.request.destination == destination.path,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func planReleaseInstallation(selectionID: String) async throws -> ManagementPreview {
    guard CoreDecoder.validID(selectionID) else { throw ManagementError.incompatible }
    let reply = try await run([
      "plan", "--action", "install-release", "--selection-id", selectionID, "--json",
    ])
    let preview = try CoreDecoder.preview(reply.stdout)
    guard preview.request.action == .installRelease, preview.request.selectionId == selectionID,
      samePath(preview.root, connection.root), samePath(preview.executable, connection.executable)
    else { throw ManagementError.mismatchedContext }
    return preview
  }

  func planInstallation(seed: URL, sha256: String) async throws -> ManagementPreview {
    let reply = try await run([
      "plan", "--action", "install-core", "--seed", seed.path, "--expected-sha256", sha256,
    ])
    let preview = try CoreDecoder.preview(reply.stdout)
    guard preview.request.action == .installCore, preview.request.seed == seed.path,
      preview.request.expectedSha256 == sha256,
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
    if let bootstrapEngine {
      let verified = try await Task.detached { try bootstrapEngine.verifiedExecutable() }.value
      guard samePath(verified.path, connection.executable) else {
        throw ManagementError.mismatchedContext
      }
      try Task.checkCancellation()
    }
    request.home = home ?? connection.home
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
