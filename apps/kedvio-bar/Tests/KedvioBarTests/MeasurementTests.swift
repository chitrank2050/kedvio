import Foundation

struct MeasurementTests {
  static func contracts() throws {
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: "/trusted/kedvio"),
      root: URL(fileURLWithPath: "/isolated/state"))
    let request: [String: Any] = ["action": "set-output-recording", "enabled": false]
    func preview(_ request: [String: Any]) throws -> ManagementPreview {
      try CoreDecoder.preview(
        JSONSerialization.data(withJSONObject: [
          "schema": 1, "id": String(repeating: "b", count: 32), "expires_at": 9_999_999_999,
          "root": connection.root.path, "executable": connection.executable.path,
          "request": request,
          "effects": [
            ["path": "/isolated/state/metrics.enabled", "change": "Disable", "network": false]
          ],
        ]))
    }
    checkEqual(MeasurementRequest.from(try preview(request).request), .recording(false))
    var extra = request
    extra["client"] = "codex"
    checkThrows(try preview(extra))
    extra = request
    extra.removeValue(forKey: "enabled")
    checkThrows(try preview(extra))
    checkEqual(
      try MeasurementRequest.enable(
        client: "claude", source: URL(fileURLWithPath: "/explicit/source"), history: "new"
      ).arguments(),
      [
        "plan", "--action", "enable-transcript-accounting", "--client", "claude", "--source-root",
        "/explicit/source", "--history", "new",
      ])
    checkThrows(try MeasurementRequest.reset(target: "claude", includeRTK: true).arguments())
    checkThrows(try MeasurementRequest.disable(client: "opencode").arguments())
    checkThrows(try MeasurementRequest.artifacts(days: UInt64.max, maxMb: 50).arguments())
    let fixture: [String: Any] = [
      "schema": 1, "kind": "storage", "executable": connection.executable.path,
      "root": connection.root.path,
      "data": [
        "artifactCount": 0, "artifactBytes": 0, "defaultRetentionDays": 7,
        "defaultMaxMb": 50, "automaticCleanup": false,
      ],
    ]
    let result = try CoreQueryDecoder.decode(
      StorageSnapshot.self, data: JSONSerialization.data(withJSONObject: fixture),
      kind: "storage", connection: connection)
    checkEqual(result.artifactCount, 0)
    checkTrue(!result.automaticCleanup)
  }

  static func installed() async throws {
    guard let path = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure("Fresh installed CLI required for measurement controls")
      return
    }
    let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = temporary.appendingPathComponent("home")
    let root = temporary.appendingPathComponent("state")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: temporary) }
    let connection = CoreConnection(executable: URL(fileURLWithPath: path), root: root, home: home)
    let queries = CoreQueryService(connection: connection)
    let settings = try await queries.measurementSettings()
    checkTrue(!settings.outputRecording)
    checkTrue(settings.claude.report?.enabled == false && settings.codex.report?.enabled == false)
    checkEqual(try await queries.storage().artifactCount, 0)
    checkTrue(!FileManager.default.fileExists(atPath: root.path))
    let service = ManagementService(connection: connection)
    let preview = try await service.planMeasurement(.recording(true))
    checkTrue(
      !FileManager.default.fileExists(atPath: root.appendingPathComponent("metrics.enabled").path))
    checkEqual(try await service.apply(preview).status, "completed")
    let after = try await queries.measurementSettings()
    checkTrue(after.outputRecording)
    checkTrue(after.claude.report?.enabled == false && after.codex.report?.enabled == false)
  }
}
