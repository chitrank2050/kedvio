import Foundation

final class IntegrationTests {
  func testCacheContractAndStaleRetention() throws {
    let fixture = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .appendingPathComponent("fixtures/cache-disabled.json")
    let data = try Data(contentsOf: fixture)
    let report = try ReportDecoder.cache(data)
    checkEqual(report.clients.count, 2)
    checkEqual(report.clients[0].status, "not_enabled")
    checkNil(report.clients[0].share)
    var state = ReportOutcome<CacheReport>()
    state.update(.success(report))
    state.update(.failure(ReportError.incompatible))
    checkTrue(state.isStale)
    checkEqual(state.value?.clients.count, 2)
    checkThrows(
      try ReportDecoder.cache(
        Data(
          String(decoding: data, as: UTF8.self)
            .replacingOccurrences(of: "not_requested", with: "future").utf8)))
  }

  func testFreshCLIPackFormatsAndFailure() async throws {
    guard let executable = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure(
        "Set KEDVIO_TEST_CLI to a freshly installed candidate to run native integration checks")
      return
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let workspace = base.appendingPathComponent("workspace ; ' literal")
    try FileManager.default.createDirectory(at: workspace, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let secret = "sk-proj-" + String(repeating: "A", count: 48)
    try Data("pub fn sample() { }\n// \(secret)\n".utf8).write(
      to: workspace.appendingPathComponent("lib.rs"))
    try Data("[{\"a\":null},{\"a\":\"true\"}]\n".utf8).write(
      to: workspace.appendingPathComponent("data.json"))
    let outside = base.appendingPathComponent("outside.txt")
    try Data("SYNTHETIC_OUTSIDE_DO_NOT_INCLUDE".utf8).write(to: outside)
    try FileManager.default.createSymbolicLink(
      at: workspace.appendingPathComponent("link.txt"), withDestinationURL: outside)
    try Data(repeating: 88, count: 2 * 1024 * 1024 + 1).write(
      to: workspace.appendingPathComponent("oversized.txt"))
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    for format in PackFormat.allCases {
      let request = PackRequest(
        executable: URL(fileURLWithPath: executable), root: base.appendingPathComponent("state"),
        workspace: workspace, format: format, budget: 32000)
      let result = try await WorkspacePackService(store: store).pack(request)
      let text = String(decoding: try result.read(), as: UTF8.self)
      checkTrue(!text.contains("SYNTHETIC_OUTSIDE_DO_NOT_INCLUDE"))
      checkTrue(!text.contains(String(repeating: "X", count: 100)))
      checkTrue(text.contains("sample"))
      checkTrue(!text.contains(secret))
      checkTrue(text.contains("REDACTED"))
      if format == .json {
        let files = try JSONSerialization.jsonObject(with: result.read()) as? [[String: Any]]
        let data = files?.first { $0["path"] as? String == "data.json" }?["content"] as? String
        checkEqual(data, "[{\"a\":null},{\"a\":\"true\"}]\n")
      }
      try store.discard(result.directory)
    }
    do {
      _ = try await WorkspacePackService(store: store).pack(
        PackRequest(
          executable: URL(fileURLWithPath: executable),
          root: base.appendingPathComponent("state"), workspace: workspace, format: .xml, budget: 1)
      )
      checkFailure("Expected unsatisfiable budget to fail")
    } catch {}
    checkTrue(
      try FileManager.default.contentsOfDirectory(atPath: store.base.path).allSatisfy {
        $0.hasPrefix(".")
      })
    let snapshot = await ReportService(
      executable: URL(fileURLWithPath: executable), root: base.appendingPathComponent("state")
    ).refresh()
    let ordinary = try snapshot.ordinary.get()
    let cache = try snapshot.cache.get()
    checkEqual(ordinary.ledgerStatus, "missing")
    checkEqual(cache.clients.count, 2)
  }
}
