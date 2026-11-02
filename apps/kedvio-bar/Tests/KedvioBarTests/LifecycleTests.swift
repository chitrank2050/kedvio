import Foundation

@MainActor
private final class ReportGate {
  var pending: [CheckedContinuation<ReportSnapshot, Never>] = []
  func load() async -> ReportSnapshot { await withCheckedContinuation { pending.append($0) } }
  func complete() {
    let ordinary = OrdinaryReport(
      ledgerStatus: "empty", eventCount: 0, estimatedTokens: nil,
      estimatedUSD: nil, costPerMillion: nil, measuredInput: nil, measuredOutput: nil)
    pending.removeFirst().resume(
      returning: ReportSnapshot(
        version: "synthetic", ordinary: .success(ordinary),
        cache: .failure(ReportError.incompatible)))
  }
}

@MainActor
final class LifecycleTests {
  private func eventually(_ predicate: () -> Bool) async throws {
    let deadline = Date().addingTimeInterval(3)
    while !predicate() && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    checkTrue(predicate())
  }
  func testObsoleteResultsAndQueuedWakeRefresh() async throws {
    let suite = "com.kedvio.companion.test.checks.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing isolated preferences")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = "/synthetic/cli"
    preferences.root = "/synthetic/state"
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let gate = ReportGate()
    let model = AppModel(
      preferences: preferences, stagingBase: base, reportLoader: { _, _ in await gate.load() })
    model.refresh()
    try await eventually { gate.pending.count == 1 }
    model.executable = "/different/cli"
    gate.complete()
    try await eventually { !model.refreshing }
    checkNil(model.ordinary.value)
    checkNil(model.version)
    model.automaticRefresh = true
    model.refresh()
    try await eventually { gate.pending.count == 1 }
    model.sleep()
    model.wake()
    gate.complete()
    try await eventually { gate.pending.count == 1 }
    checkNil(model.ordinary.value)
    gate.complete()
    try await eventually { !model.refreshing }
    checkEqual(model.ordinary.value?.ledgerStatus, "empty")
    checkTrue(model.cache.error != nil)
    await model.shutdown()
  }
}
