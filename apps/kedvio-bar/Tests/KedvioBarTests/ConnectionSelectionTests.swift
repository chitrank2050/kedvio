import Foundation

@MainActor
final class ConnectionSelectionTests {
  func testRootPrecedence() throws {
    let home = URL(fileURLWithPath: "/synthetic/home")
    checkEqual(
      try ConnectionRoot.resolve(
        saved: "/saved/state", environment: ["KEDVIO_ROOT": "/env/state"], home: home
      ).path,
      "/saved/state")
    checkEqual(
      try ConnectionRoot.resolve(saved: nil, environment: ["KEDVIO_ROOT": "/env/state"], home: home)
        .path,
      "/env/state")
    checkEqual(
      try ConnectionRoot.resolve(saved: nil, environment: ["KEDVIO_ROOT": ""], home: home).path,
      "/synthetic/home/Library/Application Support/Kedvio")
    checkThrows(try ConnectionRoot.resolve(saved: "relative", environment: [:], home: home))
    checkThrows(
      try ConnectionRoot.resolve(saved: nil, environment: ["KEDVIO_ROOT": "relative"], home: home))
    checkThrows(try ConnectionCandidate(executablePath: "relative", rootPath: "/state"))
  }

  func testUnsafeLocationIsRejectedBeforeExecution() async throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let executable = base.appendingPathComponent("Untrusted.app/Contents/MacOS/kedvio")
    let marker = base.appendingPathComponent("executed")
    try FileManager.default.createDirectory(
      at: executable.deletingLastPathComponent(), withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let quoted = "'" + marker.path.replacingOccurrences(of: "'", with: "'\\''") + "'"
    try Data("#!/bin/sh\n/usr/bin/touch \(quoted)\n".utf8).write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    do {
      _ = try await ConnectionSelection().validate(
        ConnectionCandidate(executable: executable, root: base.appendingPathComponent("state")),
        home: base)
      checkFailure("App-bundle paths cannot be selected for ordinary management")
    } catch {}
    checkTrue(!FileManager.default.fileExists(atPath: marker.path))
  }

  func testConcurrentSwitchDiscardsOlderReply() async throws {
    let suite = "com.kedvio.companion.test.connection.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing isolated defaults")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    let first = ConnectionCandidate(
      executable: URL(fileURLWithPath: "/first/kedvio"), root: URL(fileURLWithPath: "/first/state"))
    let second = ConnectionCandidate(
      executable: URL(fileURLWithPath: "/second/kedvio"),
      root: URL(fileURLWithPath: "/second/state"))
    let gate = ConnectionTestGate()
    let snapshot = try Self.snapshot(second)
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let model = AppModel(
      preferences: preferences, stagingBase: base,
      reportLoader: { _, _ in
        ReportSnapshot(
          version: snapshot.inspection.coreVersion, ordinary: .failure(CLIError.cancelled),
          cache: .failure(CLIError.cancelled), inspection: .success(snapshot.inspection))
      },
      connectionInspector: { candidate, _ in try await gate.wait(candidate) })
    let older = Task { await model.selectConnection(first) }
    try await eventually { gate.pending.count == 1 }
    let newer = Task { await model.selectConnection(second) }
    try await eventually { gate.pending.count == 2 }
    gate.pending[1].1.resume(returning: snapshot)
    await newer.value
    gate.pending[0].1.resume(returning: try Self.snapshot(first))
    await older.value
    checkEqual(model.executable, "/second/kedvio")
    checkEqual(model.root, "/second/state")
    checkEqual(preferences.executable, "/second/kedvio")
    checkEqual(model.inspection.value?.root, "/second/state")
    checkTrue(!model.selectingConnection)
    await model.shutdown()
  }

  func testBusySwitchIsDeferred() async throws {
    let suite = "com.kedvio.companion.test.connection.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      return checkFailure("Missing isolated defaults")
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = "/original/kedvio"
    preferences.root = "/original/state"
    var calls = 0
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let model = AppModel(
      preferences: preferences, stagingBase: base,
      connectionInspector: { candidate, _ in
        calls += 1
        return try Self.snapshot(candidate)
      })
    model.packing = true
    await model.selectConnection(
      ConnectionCandidate(
        executable: URL(fileURLWithPath: "/other/kedvio"),
        root: URL(fileURLWithPath: "/other/state")))
    checkEqual(calls, 0)
    checkEqual(preferences.executable, "/original/kedvio")
    checkTrue(model.connectionError != nil)
    model.packing = false
    await model.shutdown()
  }

  private func eventually(_ predicate: () -> Bool) async throws {
    let deadline = Date().addingTimeInterval(3)
    while !predicate(), Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    checkTrue(predicate())
  }

  func testShutdownCancelsConnectionInspection() async throws {
    let suite = "com.kedvio.companion.test.connection.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      return checkFailure("Missing isolated defaults")
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    var started = false
    var cancelled = false
    let model = AppModel(
      preferences: Preferences(defaults: defaults), stagingBase: base,
      connectionInspector: { candidate, _ in
        started = true
        do { try await Task.sleep(nanoseconds: 10_000_000_000) } catch {
          cancelled = true
          throw error
        }
        return try Self.snapshot(candidate)
      })
    let selection = Task {
      await model.selectConnection(
        ConnectionCandidate(
          executable: URL(fileURLWithPath: "/other/kedvio"),
          root: URL(fileURLWithPath: "/other/state")))
    }
    try await eventually { started }
    await model.shutdown()
    checkTrue(cancelled)
    checkTrue(!model.selectingConnection)
    selection.cancel()
    await selection.value
  }

  private static func snapshot(_ candidate: ConnectionCandidate) throws -> ConnectionSnapshot {
    let data = try JSONSerialization.data(withJSONObject: [
      "schema": 1, "core_version": "synthetic", "executable": candidate.executable.path,
      "root": candidate.root.path, "management_schema": 1, "cache_schema": 1,
      "integrations": [],
      "consent": ["ordinary": "not_enabled", "claude": "disabled", "codex": "disabled"],
    ])
    return ConnectionSnapshot(candidate: candidate, inspection: try CoreDecoder.inspection(data))
  }

  func testInvalidSwitchPreservesConnection() async throws {
    let suite = "com.kedvio.companion.test.connection.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite),
      let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"]
    else {
      checkFailure("A freshly installed candidate is required")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let preferences = Preferences(defaults: defaults)
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("cache"),
      managementHome: base)
    let candidate = ConnectionCandidate(
      executable: URL(fileURLWithPath: cli), root: base.appendingPathComponent("state"))
    await model.selectConnection(candidate)
    checkEqual(model.executable, cli)
    checkEqual(model.root, candidate.root.path)
    checkEqual(model.inspection.value?.root, candidate.root.path)
    await model.selectConnection(
      ConnectionCandidate(
        executable: base.appendingPathComponent("missing"),
        root: base.appendingPathComponent("other")))
    checkEqual(model.executable, cli)
    checkEqual(preferences.executable, cli)
    checkEqual(preferences.root, candidate.root.path)
    checkEqual(model.inspection.value?.root, candidate.root.path)
    checkTrue(model.connectionError != nil)
    checkTrue(!model.selectingConnection)
    await model.selectConnection(
      ConnectionCandidate(
        executable: URL(fileURLWithPath: "/usr/bin/true"),
        root: base.appendingPathComponent("other")))
    checkEqual(preferences.executable, cli)
    checkEqual(preferences.root, candidate.root.path)
    checkTrue(model.connectionError != nil)
    await model.shutdown()
  }
}

@MainActor
private final class ConnectionTestGate {
  var pending: [(ConnectionCandidate, CheckedContinuation<ConnectionSnapshot, Error>)] = []
  func wait(_ candidate: ConnectionCandidate) async throws -> ConnectionSnapshot {
    try await withCheckedThrowingContinuation { pending.append((candidate, $0)) }
  }
}
