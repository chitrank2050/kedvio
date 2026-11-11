import Foundation

struct SetupJourneyTests {
  static func orderedReviews() {
    var session = SetupSession()
    session.client = "codex"
    session.step = .capabilities
    session.selectedCapabilities = ["optimizer", "tool:context7"]
    session.beginReview(capability: "optimizer", id: "one", action: .enableOptimizer)
    checkEqual(session.step, .review)
    session.receiveOperation(id: "other", status: "completed")
    checkEqual(session.step, .review)
    session.receiveOperation(id: "one", status: "partial")
    checkEqual(session.step, .result)
    checkTrue(session.completedCapabilities.isEmpty)
    session.continueSelection()
    session.beginReview(capability: "optimizer", id: "two", action: .enableOptimizer)
    session.receiveOperation(id: "two", status: "completed")
    checkEqual(session.remainingCapabilities, ["tool:context7"])
    session.continueSelection()
    session.beginReview(capability: "tool:context7", id: "three", action: .installTool)
    session.receiveOperation(id: "three", status: "completed")
    checkTrue(session.remainingCapabilities.isEmpty)
    checkEqual(session.completedCapabilities.count, 2)
  }
  @MainActor static func selectedHomeAndBootstrapVerification() async throws {
    let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = temporary.appendingPathComponent("home")
    let root = temporary.appendingPathComponent("state")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: temporary) }
    let executable = temporary.appendingPathComponent("fixture-core")
    try Data(
      "#!/bin/sh\nprintf '%s' \"$HOME\" > \"$KEDVIO_ROOT/home-probe\"\nprintf '%s' '{\"schema\":1,\"error\":{\"code\":\"unsupported_action\",\"message\":\"Synthetic failure\"}}'\nexit 1\n"
        .utf8
    ).write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    let connection = CoreConnection(executable: executable, root: root, home: home)
    do {
      _ = try await ManagementService(connection: connection).plan(
        .optimizer(client: "codex", enabled: true))
      checkFailure("Expected controlled fixture failure")
    } catch ManagementError.backend {} catch { throw error }
    checkEqual(
      try String(contentsOf: root.appendingPathComponent("home-probe"), encoding: .utf8), home.path)
    try FileManager.default.removeItem(at: root.appendingPathComponent("home-probe"))
    let engine = PackagedEngine(
      executable: executable, sha256: String(repeating: "0", count: 64), version: "fixture")
    do {
      _ = try await ManagementService(connection: connection, bootstrapEngine: engine).plan(
        .installRelease(selectionID: String(repeating: "a", count: 32)))
      checkFailure("Expected bootstrap hash rejection")
    } catch ManagementError.incompatible {} catch { throw error }
    checkTrue(
      !FileManager.default.fileExists(atPath: root.appendingPathComponent("home-probe").path))
  }

  @MainActor static func installedOrderedSetup() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      return checkFailure("Fresh installed CLI required")
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = base.appendingPathComponent("home")
    let workspace = base.appendingPathComponent("workspace")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: workspace, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let suite = "com.kedvio.companion.test.setup.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else { return checkFailure("Defaults") }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = cli
    preferences.root = base.appendingPathComponent("state").path
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("staging"),
      managementHome: home)
    defer { model.finishWelcome() }
    model.refresh()
    try await wait(model)
    let options = SetupCapability.options(client: "codex", core: model.inspection.value, tools: nil)
    checkTrue(options.contains { $0.id == "optimizer" && $0.available })
    checkTrue(options.contains { $0.id == "workspace_mcp" && $0.available })
    for request in [
      NativeManagementRequest.optimizer(client: "codex", enabled: true),
      .connectMcp(client: "codex", roots: [workspace], artifacts: []),
    ] {
      model.reviewRequest(request)
      try await wait(model)
      checkTrue(model.managementPreview != nil)
      checkEqual(preferences.welcomeCompleted, false)
      model.applyReviewedIntegration()
      try await wait(model)
      checkEqual(model.managementOperation?.status, "completed")
      checkEqual(preferences.welcomeCompleted, false)
    }
    let configured = SetupCapability.options(
      client: "codex", core: model.inspection.value, tools: nil)
    checkTrue(configured.filter { $0.configured }.count == 2)
    checkTrue(configured.allSatisfy { !$0.available })
    model.finishWelcome()
    checkTrue(preferences.welcomeCompleted)
    await model.shutdown()
  }
  @MainActor private static func wait(_ model: AppModel) async throws {
    let deadline = Date().addingTimeInterval(20)
    while (model.managementBusy || model.refreshing) && Date() < deadline {
      try await Task.sleep(nanoseconds: 5_000_000)
    }
    checkTrue(!model.managementBusy && !model.refreshing)
  }

}
