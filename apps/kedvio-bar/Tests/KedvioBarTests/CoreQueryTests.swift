import Foundation

struct CoreQueryTests {
  static func run() throws {
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: "/trusted/kedvio"),
      root: URL(fileURLWithPath: "/isolated/state"))
    let fixture: [String: Any] = [
      "schema": 1, "kind": "tools", "executable": "/trusted/kedvio", "root": "/isolated/state",
      "data": ["tools": []],
    ]
    func decode(_ object: [String: Any]) throws -> ToolsSnapshot {
      try CoreQueryDecoder.decode(
        ToolsSnapshot.self, data: JSONSerialization.data(withJSONObject: object), kind: "tools",
        connection: connection)
    }
    checkTrue(try decode(fixture).tools.isEmpty)
    for (key, value) in [
      ("schema", 2 as Any), ("kind", "other"), ("executable", "/other/kedvio"),
      ("root", "/other/state"), ("data", NSNull()),
    ] {
      var changed = fixture
      changed[key] = value
      checkThrows(try decode(changed))
    }
    var missing = fixture
    missing.removeValue(forKey: "schema")
    checkThrows(try decode(missing))
    checkThrows(
      try CoreQueryDecoder.decode(
        ToolsSnapshot.self, data: Data(repeating: 32, count: 2 * 1024 * 1024 + 1), kind: "tools",
        connection: connection))
  }
  static func installedTools() async throws {
    guard let path = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else { return }
    let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = temporary.appendingPathComponent("home")
    let root = temporary.appendingPathComponent("state")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: temporary) }
    let connection = CoreConnection(executable: URL(fileURLWithPath: path), root: root, home: home)
    let inspection = try await connection.inspect()
    checkTrue(inspection.managementActions?.contains("query-tools") == true)
    let snapshot = try await CoreQueryService(connection: connection).tools()
    checkEqual(snapshot.tools.count, 6)
    checkTrue(snapshot.tools.allSatisfy({ $0.currentVersion == nil && $0.ownership == "missing" }))
    checkTrue(!FileManager.default.fileExists(atPath: root.path))
    checkTrue(try FileManager.default.contentsOfDirectory(atPath: home.path).isEmpty)
  }

  static func toolPreview() throws {
    var request: [String: Any] = [
      "action": "remove-tool", "tool_id": "context7", "clients": ["codex"],
    ]
    func data() throws -> Data {
      try JSONSerialization.data(withJSONObject: [
        "schema": 1, "id": String(repeating: "a", count: 32),
        "expires_at": UInt64(Date().timeIntervalSince1970) + 900, "root": "/isolated/state",
        "executable": "/trusted/kedvio", "request": request,
        "effects": [
          [
            "path": "/isolated/state/tools/context7", "change": "Remove owned tool",
            "network": false,
          ]
        ],
      ])
    }
    checkEqual(try CoreDecoder.preview(data()).request.toolId, "context7")
    request["client"] = "codex"
    checkThrows(try CoreDecoder.preview(data()))
    request.removeValue(forKey: "client")
    request["clients"] = ["codex", "codex"]
    checkThrows(try CoreDecoder.preview(data()))
    request["clients"] = ["unknown"]
    checkThrows(try CoreDecoder.preview(data()))
    request["clients"] = ["codex"]
    request["tool_id"] = "../outside"
    checkThrows(try CoreDecoder.preview(data()))
  }

}
