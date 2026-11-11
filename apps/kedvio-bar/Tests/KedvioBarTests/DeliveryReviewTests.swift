import Darwin
import Foundation

struct DeliveryReviewTests {
  static func setupConnectionAndReplacement() {
    var setup = SetupSession()
    setup.bindConnection(executable: "/one/kedvio", root: "/one/state")
    setup.client = "codex"
    setup.step = .capabilities
    setup.selectedCapabilities = ["optimizer", "workspace_mcp"]
    setup.beginReview(capability: "optimizer", id: "old", action: .enableOptimizer)
    setup.beginReview(capability: "optimizer", id: "replacement", action: .enableOptimizer)
    setup.receiveOperation(id: "replacement", status: "completed")
    checkEqual(setup.completedCapabilities["optimizer"], "replacement")
    setup.bindConnection(executable: "/one/kedvio", root: "/one/state")
    checkEqual(setup.completedCapabilities.count, 1)
    setup.bindConnection(executable: "/two/kedvio", root: "/two/state")
    checkTrue(setup.completedCapabilities.isEmpty)
    checkTrue(setup.selectedCapabilities.isEmpty)
    checkNil(setup.reviewID)
    checkEqual(setup.step, .client)
  }

  @MainActor static func shutdownJoinsSupersededProcesses() async throws {
    let closed = NativeJobs()
    await closed.shutdown()
    var ranAfterClose = false
    await closed.start { ranAfterClose = true }.value
    checkTrue(!ranAfterClose)
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let executable = base.appendingPathComponent("fixture")
    let marker = base.appendingPathComponent("pids")
    try Data(
      "#!/bin/sh\ntrap '' TERM\nprintf '%s\\n' $$ >> \"$KEDVIO_ROOT/pids\"\nwhile :; do /bin/sleep 1; done\n"
        .utf8
    ).write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    let connection = CoreConnection(executable: executable, root: base)
    let tools = ToolsCoordinator()
    tools.refresh(connection)
    try await waitForLines(marker, count: 1)
    tools.refresh(connection)
    try await waitForLines(marker, count: 2)
    await tools.shutdown()
    let pids = try String(contentsOf: marker, encoding: .utf8).split(separator: "\n").compactMap {
      Int32($0)
    }
    checkEqual(pids.count, 2)
    for pid in pids { checkTrue(kill(pid, 0) != 0) }
  }
  private static func waitForLines(_ marker: URL, count: Int) async throws {
    let deadline = Date().addingTimeInterval(5)
    while Date() < deadline {
      if let value = try? String(contentsOf: marker, encoding: .utf8),
        value.split(separator: "\n").count >= count
      {
        return
      }
      try await Task.sleep(nanoseconds: 5_000_000)
    }
    checkFailure("Fixture did not start")
  }
}
