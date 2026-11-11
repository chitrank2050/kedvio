import Foundation

struct ContextQueryTests {
  static func contracts() throws {
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: "/trusted/kedvio"),
      root: URL(fileURLWithPath: "/isolated/state"))
    let fixture: [String: Any] = [
      "schema": 1, "kind": "outline", "executable": connection.executable.path,
      "root": connection.root.path,
      "data": [
        "schema": 1, "kind": "outline", "content": "fn example()", "estimated_tokens": 3,
        "warnings": ["Approximate lexical outline"],
      ],
    ]
    let result = try CoreQueryDecoder.decode(
      WorkspaceResult.self, data: JSONSerialization.data(withJSONObject: fixture), kind: "outline",
      connection: connection)
    checkEqual(result.kind, "outline")
    checkEqual(result.estimatedTokens, 3)
    var missing = fixture
    missing["data"] = NSNull()
    checkThrows(
      try CoreQueryDecoder.decode(
        WorkspaceResult.self, data: JSONSerialization.data(withJSONObject: missing),
        kind: "outline", connection: connection))
    missing.removeValue(forKey: "schema")
    checkThrows(
      try CoreQueryDecoder.decode(
        WorkspaceResult.self, data: JSONSerialization.data(withJSONObject: missing),
        kind: "outline", connection: connection))
  }
  static func timeoutAndCancellation() async throws {
    let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: temporary, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: temporary) }
    let executable = temporary.appendingPathComponent("slow-core")
    try Data("#!/bin/sh\nexec /bin/sleep 5\n".utf8).write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    let connection = CoreConnection(
      executable: executable, root: temporary.appendingPathComponent("state"))
    do {
      _ = try await CoreQueryService(connection: connection, timeout: 0.05).benchmark()
      checkFailure("Expected benchmark query timeout")
    } catch { checkEqual(error.localizedDescription, CLIError.timeout.localizedDescription) }
    let task = Task { try await CoreQueryService(connection: connection).benchmark() }
    task.cancel()
    do {
      _ = try await task.value
      checkFailure("Expected benchmark cancellation")
    } catch {
      checkTrue(
        error is CancellationError
          || error.localizedDescription == CLIError.cancelled.localizedDescription)
    }
  }
  static func installed() async throws {
    guard let path = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure("Fresh installed CLI required")
      return
    }
    let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = temporary.appendingPathComponent("home")
    let workspace = temporary.appendingPathComponent("workspace")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: workspace, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: temporary) }
    let file = workspace.appendingPathComponent("main.rs")
    try Data("pub fn example() {}\n".utf8).write(to: file)
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: path), root: temporary.appendingPathComponent("state"),
      home: home)
    let queries = CoreQueryService(connection: connection)
    checkTrue(try await queries.outline(path: file).content.contains("example"))
    checkTrue(
      try await queries.map(workspace: workspace, maxTokens: 500).content.contains("main.rs"))
    checkTrue(!FileManager.default.fileExists(atPath: connection.root.path))
  }
}
