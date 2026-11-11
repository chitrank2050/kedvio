import CryptoKit
import Foundation

final class ManagementTests {
  func testInspectionStatesAndSchemas() throws {
    let json = """
      {"schema":1,"core_version":"0.3.2","executable":"/trusted/kedvio","root":"/isolated/state","management_schema":1,"cache_schema":1,"integrations":[{"client":"codex","mechanism":"managed_guidance","status":"configured","enabled":false,"reason":"Verified configuration; execution not observed","activity":null,"supported_actions":["disable-optimizer"]}],"consent":{"ordinary":"not_enabled","claude":"unavailable","codex":"disabled"}}
      """
    let data = Data(json.utf8)
    let report = try CoreDecoder.inspection(data)
    checkEqual(report.schema, 1)
    checkEqual(report.integrations.first?.status, .configured)
    checkNil(report.integrations.first?.activity)
    checkEqual(report.consent.ordinary, .notEnabled)
    checkEqual(report.consent.claude, .unavailable)
    checkEqual(report.integrations.first?.enabled, false)
    checkThrows(
      try CoreDecoder.inspection(
        Data(json.replacingOccurrences(of: "\"schema\":1", with: "\"schema\":99").utf8)))
    checkThrows(
      try CoreDecoder.inspection(
        Data(
          json.replacingOccurrences(
            of: "\"status\":\"configured\"", with: "\"status\":\"live_saving\""
          ).utf8)))
    checkThrows(
      try CoreDecoder.inspection(
        Data(json.replacingOccurrences(of: "\"enabled\":false", with: "\"enabled\":0").utf8)))
  }
  func testConnectionRejectsDifferentEngineAndRoot() throws {
    let json = """
      {"schema":1,"core_version":"0.3.2","executable":"/trusted/kedvio","root":"/isolated/state","management_schema":1,"cache_schema":1,"integrations":[],"consent":{"ordinary":"not_enabled","claude":"unavailable","codex":"disabled"}}
      """
    let report = try CoreDecoder.inspection(Data(json.utf8))
    let connection = CoreConnection(
      executable: URL(fileURLWithPath: "/trusted/kedvio"),
      root: URL(fileURLWithPath: "/isolated/state"))
    try connection.validate(report)
    checkThrows(
      try CoreConnection(
        executable: URL(fileURLWithPath: "/different/kedvio"), root: connection.root
      ).validate(report))
    checkThrows(
      try CoreConnection(
        executable: connection.executable, root: URL(fileURLWithPath: "/different/state")
      ).validate(report))
  }

  func testConnectionRejectsBundledSeedAndAlias() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let seed = base.appendingPathComponent("Kedvio.app/Contents/Helpers/kedvio")
    try FileManager.default.createDirectory(
      at: seed.deletingLastPathComponent(), withIntermediateDirectories: true)
    try Data("seed".utf8).write(to: seed)
    let alias = base.appendingPathComponent("alias")
    try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: seed)
    for executable in [seed, alias] {
      let report = try CoreDecoder.inspection(
        Data(
          """
          {"schema":1,"core_version":"0.3.2","executable":"\(seed.path)","root":"/isolated/state","management_schema":1,"cache_schema":1,"integrations":[],"consent":{"ordinary":"not_enabled","claude":"unavailable","codex":"disabled"}}
          """.utf8))
      checkThrows(
        try CoreConnection(executable: executable, root: URL(fileURLWithPath: "/isolated/state"))
          .validate(report))
    }
  }

  func testConnectionRejectsEphemeralStateRoot() throws {
    for path in ["/trusted/Kedvio.app/state", "/trusted/staging/state"] {
      let report = try CoreDecoder.inspection(
        Data(
          """
          {"schema":1,"core_version":"0.3.2","executable":"/trusted/kedvio","root":"\(path)","management_schema":1,"cache_schema":1,"integrations":[],"consent":{"ordinary":"not_enabled","claude":"unavailable","codex":"disabled"}}
          """.utf8))
      checkThrows(
        try CoreConnection(
          executable: URL(fileURLWithPath: "/trusted/kedvio"), root: URL(fileURLWithPath: path)
        ).validate(report))
    }
  }

  func testReviewedNativeRoundTripUsesOnlySyntheticHome() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure("Fresh CLI required")
      return
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(
      "kedvio-management-\(UUID().uuidString)")
    let home = base.appendingPathComponent("home")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let service = ManagementService(
      connection: CoreConnection(
        executable: URL(fileURLWithPath: cli), root: base.appendingPathComponent("state")),
      home: home)
    let preview = try await service.plan(.enableOptimizer, client: "codex")
    checkEqual(preview.request.client, "codex")
    let result = try await service.apply(preview)
    checkEqual(result.status, "completed")
    checkEqual(try await service.operation(preview.id).status, "completed")
    checkTrue(
      FileManager.default.fileExists(atPath: home.appendingPathComponent(".codex/AGENTS.md").path))
    checkTrue(
      !FileManager.default.fileExists(
        atPath: base.appendingPathComponent("state/metrics.enabled").path))
    let removal = try await service.plan(.disableOptimizer, client: "codex")
    checkEqual(try await service.apply(removal).status, "completed")
  }

  @MainActor
  func testWorkspaceFreeControlsUseReviewedSyntheticProfile() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure("Fresh CLI required")
      return
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(
      "kedvio-native-model-\(UUID().uuidString)")
    let home = base.appendingPathComponent("home")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let suite = "com.kedvio.companion.test.management.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing test preferences")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = cli
    preferences.root = base.appendingPathComponent("state").path
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("staging"),
      managementHome: home)
    let json = """
      {"schema":1,"core_version":"0.3.2","executable":"\(cli)","root":"\(preferences.root)","management_schema":1,"cache_schema":1,"integrations":[{"client":"codex","mechanism":"managed_guidance","status":"not_configured","enabled":false,"reason":"Not configured","activity":null,"supported_actions":["enable-optimizer"]}],"consent":{"ordinary":"not_enabled","claude":"not_enabled","codex":"not_enabled"}}
      """
    model.inspection.update(.success(try CoreDecoder.inspection(Data(json.utf8))))
    checkNil(model.workspace)
    model.reviewIntegration(.enableOptimizer, client: "codex")
    let deadline = Date().addingTimeInterval(10)
    while model.managementBusy && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    if model.managementPreview == nil {
      checkFailure(
        "Missing reviewed plan: \(model.managementStatus ?? "no status") busy=\(model.managementBusy) configured=\(model.configured)"
      )
    }
    checkTrue(
      !FileManager.default.fileExists(atPath: home.appendingPathComponent(".codex/AGENTS.md").path))
    if let oldReview = model.managementPreview {
      model.regenerateReview(oldReview)
      while model.managementBusy && Date() < deadline {
        try await Task.sleep(nanoseconds: 1_000_000)
      }
      checkTrue(model.managementPreview?.id != oldReview.id)
      checkEqual(model.managementPreview?.request.client, "codex")
      checkEqual(model.managementPreview?.request.action, .enableOptimizer)
      checkTrue(
        !FileManager.default.fileExists(
          atPath: home.appendingPathComponent(".codex/AGENTS.md").path))
      let replacementID = model.managementPreview?.id
      model.regenerateReview(oldReview)
      checkEqual(model.managementPreview?.id, replacementID)
      checkTrue(!model.managementBusy)
    }
    model.applyReviewedIntegration()
    while model.managementBusy && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    checkTrue(!model.managementBusy)
    checkTrue(
      FileManager.default.fileExists(atPath: home.appendingPathComponent(".codex/AGENTS.md").path))
    checkTrue(
      !FileManager.default.fileExists(
        atPath: base.appendingPathComponent("state/metrics.enabled").path))
    await model.shutdown()
  }

  func testInstanceLockExcludesSecondLaunchAndReleases() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    var first: InstanceLock? = try InstanceLock.acquire(identity: "test", directory: base)
    checkTrue(first != nil)
    checkThrows(try InstanceLock.acquire(identity: "test", directory: base))
    first = nil
    let replacement = try InstanceLock.acquire(identity: "test", directory: base)
    try withExtendedLifetime(replacement) {
      checkThrows(try InstanceLock.acquire(identity: "test", directory: base))
    }
  }

  func testSyntheticProfileCannotRedirectDistributionHome() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let arguments = ["Kedvio", "--test-home", base.path]
    checkNil(SyntheticProfile.home(identity: "com.kedvio.companion", arguments: arguments))
    checkNil(
      SyntheticProfile.home(
        identity: "com.kedvio.companion.test.fixture",
        arguments: ["Kedvio", "--test-home", "/Users/real-profile"]))
    checkTrue(
      SyntheticProfile.home(identity: "com.kedvio.companion.test.fixture", arguments: arguments)
        != nil)
  }

  @MainActor
  func testAppFirstBootstrapConnectsDurableEngineWithoutWorkspace() async throws {
    guard let cli = ProcessInfo.processInfo.environment["KEDVIO_TEST_CLI"] else {
      checkFailure("Fresh CLI required")
      return
    }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(
      "kedvio-bootstrap-model-\(UUID().uuidString)")
    let home = base.appendingPathComponent("home")
    let helpers = base.appendingPathComponent("Kedvio.app/Contents/Helpers")
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: helpers, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let seed = helpers.appendingPathComponent("kedvio")
    try FileManager.default.copyItem(at: URL(fileURLWithPath: cli), to: seed)
    let hash = try await CLIProcessRunner().run(
      CLIRequest(
        executable: URL(fileURLWithPath: "/usr/bin/shasum"), arguments: ["-a", "256", seed.path],
        root: base))
    guard let sha = String(decoding: hash.stdout, as: UTF8.self).split(separator: " ").first else {
      checkFailure("Missing fixture hash")
      return
    }
    let suite = "com.kedvio.companion.test.bootstrap.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing fixture preferences")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.root = base.appendingPathComponent("durable").path
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("cache"),
      managementHome: home,
      packagedEngine: PackagedEngine(executable: seed, sha256: String(sha), version: "synthetic"))
    checkNil(model.workspace)
    model.reviewEngineInstallation()
    let deadline = Date().addingTimeInterval(20)
    while model.managementBusy && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    if model.managementPreview == nil {
      checkFailure("Missing bootstrap review: \(model.managementStatus ?? "unknown")")
    }
    let installed = URL(fileURLWithPath: preferences.root).appendingPathComponent("bin/kedvio")
    checkTrue(!FileManager.default.fileExists(atPath: installed.path))
    model.applyReviewedIntegration()
    while model.managementBusy && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    checkTrue(!model.managementBusy)
    checkEqual(model.executable, installed.path)
    checkTrue(
      !FileManager.default.fileExists(
        atPath: URL(fileURLWithPath: preferences.root).appendingPathComponent("metrics.enabled")
          .path))
    try FileManager.default.removeItem(at: base.appendingPathComponent("Kedvio.app"))
    _ = try await CoreConnection(
      executable: installed, root: URL(fileURLWithPath: preferences.root), home: home
    ).inspect()
    await model.shutdown()
  }

  func testExistingCandidatesAreMetadataOnly() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let bin = base.appendingPathComponent(".cargo/bin")
    try FileManager.default.createDirectory(at: bin, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let cli = bin.appendingPathComponent("kedvio")
    let marker = base.appendingPathComponent("unexpected-execution")
    try "#!/bin/sh\ntouch '\(marker.path)'\n".write(to: cli, atomically: true, encoding: .utf8)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: cli.path)
    let candidates = EngineCandidates.discover(
      root: base.appendingPathComponent("state"), home: base)
    checkTrue(candidates.contains(cli))
    checkTrue(!FileManager.default.fileExists(atPath: marker.path))
  }

  func testPackagedSeedIntegrityIsCheckedBeforeExecution() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let app = base.appendingPathComponent("Fixture.app")
    let helpers = app.appendingPathComponent("Contents/Helpers")
    let resources = app.appendingPathComponent("Contents/Resources")
    try FileManager.default.createDirectory(at: helpers, withIntermediateDirectories: true)
    try FileManager.default.createDirectory(at: resources, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let plist: [String: Any] = [
      "CFBundleIdentifier": "com.kedvio.companion.test.seed", "CFBundlePackageType": "APPL",
      "CFBundleExecutable": "KedvioBar",
    ]
    try PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0).write(
      to: app.appendingPathComponent("Contents/Info.plist"))
    let bytes = Data("trusted fixture, never execute".utf8)
    let executable = helpers.appendingPathComponent("kedvio")
    try bytes.write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    let sha = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
    try JSONSerialization.data(withJSONObject: [
      "schema": 1, "sha256": sha, "core_version": "synthetic",
    ]).write(to: resources.appendingPathComponent("engine.json"))
    guard let bundle = Bundle(url: app) else {
      checkFailure("Missing fixture bundle")
      return
    }
    checkTrue(PackagedEngine.load(bundle: bundle) != nil)
    try Data("changed executable".utf8).write(to: executable)
    checkNil(PackagedEngine.load(bundle: bundle))
  }

}
