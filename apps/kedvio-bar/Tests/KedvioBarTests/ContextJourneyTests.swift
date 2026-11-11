import Foundation

struct ContextJourneyTests {
  @MainActor static func draftsInvalidateResults() async throws {
    let coordinator = ContextTaskCoordinator()
    checkTrue(!coordinator.canRun)
    coordinator.kind = .outline
    coordinator.path = "/synthetic/file.rs"
    checkTrue(coordinator.canRun)
    coordinator.kind = .map
    coordinator.budget = "0"
    checkTrue(!coordinator.canRun)
    coordinator.budget = "invalid"
    checkTrue(!coordinator.canRun)
    coordinator.budget = "500"
    checkTrue(coordinator.canRun)
    coordinator.path = "relative"
    checkTrue(!coordinator.canRun)
    coordinator.kind = .expand
    coordinator.artifactID = "../bad"
    checkTrue(!coordinator.canRun)
    coordinator.artifactID = "12345678"
    checkTrue(coordinator.canRun)
    coordinator.invalidate()
    checkNil(coordinator.result)
  }
  @MainActor static func installedPreviewAndInvalidation() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      return checkFailure("Installed CLI required")
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = base.appendingPathComponent("home")
    let workspace = base.appendingPathComponent("workspace")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: workspace, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let source = workspace.appendingPathComponent("main.rs")
    try Data("pub fn example() {}\n".utf8).write(to: source)
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    let task = ContextTaskCoordinator()
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: cli), root: base.appendingPathComponent("state"), home: home)
    task.path = source.path
    task.run(connection: connection, store: store)
    await task.waitForCompletion()
    checkTrue(task.result?.preview.contains("example") == true)
    let staged = task.result?.directory
    task.path = workspace.path
    checkNil(task.result)
    if let staged { checkTrue(!FileManager.default.fileExists(atPath: staged.path)) }
    task.kind = .map
    task.run(connection: connection, store: store)
    await task.waitForCompletion()
    checkTrue(task.result != nil)
    task.run(connection: connection, store: store)
    task.invalidate()
    await task.waitForCompletion()
    checkNil(task.result)
    checkTrue(!task.busy)
    await task.shutdown()
  }

  @MainActor static func connectionWaitsForContextExport() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      return checkFailure("Installed CLI required")
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let home = base.appendingPathComponent("home")
    let workspace = base.appendingPathComponent("workspace")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: workspace, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let source = workspace.appendingPathComponent("main.rs")
    try Data("pub fn export_example() {}\n".utf8).write(to: source)
    let suite = "com.kedvio.companion.test.export.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else { return checkFailure("Defaults") }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = cli
    preferences.root = base.appendingPathComponent("state").path
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("staging"),
      managementHome: home)
    let task = model.contextTask(.outline)
    task.path = source.path
    task.run(connection: model.currentConnection, store: model.store)
    await task.waitForCompletion()
    checkTrue(task.result != nil)
    task.export(to: base.appendingPathComponent("export.txt"))
    checkTrue(model.busy)
    await model.selectConnection(
      ConnectionCandidate(
        executable: URL(fileURLWithPath: "/missing/kedvio"),
        root: base.appendingPathComponent("other-state")))
    checkTrue(model.connectionError?.hasPrefix("Wait") == true)
    checkEqual(model.executable, cli)
    await model.shutdown()
    checkTrue(!task.exporting)
  }

}
