import Foundation

@MainActor
final class ManagementLifecycleTests {
  func testQuitWaitsForPendingAndCommittedOperations() async throws {
    for committedBeforeCancellation in [false, true] {
      let base = FileManager.default.temporaryDirectory.appendingPathComponent(
        "kedvio-operation-\(UUID().uuidString)")
      try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
      defer { try? FileManager.default.removeItem(at: base) }
      let cli = base.appendingPathComponent("core")
      let root = base.appendingPathComponent("state")
      let id = String(repeating: "a", count: 32)
      func writeJSON(_ name: String, _ value: [String: Any]) throws {
        try JSONSerialization.data(withJSONObject: value).write(
          to: base.appendingPathComponent(name))
      }
      try writeJSON(
        "plan.json",
        [
          "schema": 1, "id": id, "expires_at": UInt64(Date().timeIntervalSince1970) + 900,
          "root": root.path, "executable": cli.path,
          "request": ["action": "enable-optimizer", "client": "codex"],
          "effects": [
            [
              "path": base.appendingPathComponent("committed").path,
              "change": "Synthetic configuration commit", "network": false,
            ]
          ],
        ])
      for status in ["completed", "cancelled", "cancellation_requested"] {
        try writeJSON(
          status + ".json",
          [
            "schema": 1, "id": id, "status": status,
            "committed": status == "completed" ? ["selected_optimizer_configuration"] : [],
          ])
      }
      let prefix = base.path.replacingOccurrences(of: "'", with: "'\\''")
      let script = """
        #!/bin/sh
        fixture='\(prefix)'
        case "$2" in
          plan) /bin/cat "$fixture/plan.json" ;;
          apply)
            /usr/bin/touch "$fixture/started"
            \(committedBeforeCancellation ? "/usr/bin/touch \"$fixture/committed\"" : ":")
            while [ ! -f "$fixture/release" ]; do /bin/sleep 0.01; done
            if [ -f "$fixture/committed" ]; then /bin/cat "$fixture/completed.json"
            elif [ -f "$fixture/cancel" ]; then /bin/cat "$fixture/cancelled.json"
            else /usr/bin/touch "$fixture/committed"; /bin/cat "$fixture/completed.json"; fi ;;
          cancel) /usr/bin/touch "$fixture/cancel"; /bin/cat "$fixture/cancellation_requested.json" ;;
          operation) /bin/cat "$fixture/completed.json" ;;
          *) exit 1 ;;
        esac
        """
      try script.write(to: cli, atomically: true, encoding: .utf8)
      try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: cli.path)
      let suite = "com.kedvio.companion.test.quit.\(UUID().uuidString)"
      guard let defaults = UserDefaults(suiteName: suite) else {
        checkFailure("Missing preferences")
        return
      }
      defer { defaults.removePersistentDomain(forName: suite) }
      let preferences = Preferences(defaults: defaults)
      preferences.executable = cli.path
      preferences.root = root.path
      let model = AppModel(
        preferences: preferences, stagingBase: base.appendingPathComponent("staging"),
        managementHome: base)
      let inspection: [String: Any] = [
        "schema": 1, "core_version": "synthetic", "executable": cli.path, "root": root.path,
        "management_schema": 1, "cache_schema": 1,
        "integrations": [
          [
            "client": "codex", "mechanism": "managed_guidance", "status": "not_configured",
            "reason": "Synthetic", "supported_actions": ["enable-optimizer"],
          ]
        ], "consent": ["ordinary": "not_enabled", "claude": "not_enabled", "codex": "not_enabled"],
      ]
      model.inspection.update(
        .success(try CoreDecoder.inspection(JSONSerialization.data(withJSONObject: inspection))))
      checkTrue(!model.managementCanCancel)
      model.reviewIntegration(.enableOptimizer, client: "codex")
      try await eventually { !model.managementBusy }
      checkTrue(model.managementPreview != nil)
      checkTrue(!model.managementCanCancel)
      model.applyReviewedIntegration()
      try await eventually {
        FileManager.default.fileExists(atPath: base.appendingPathComponent("started").path)
      }
      checkTrue(model.managementCanCancel)
      let shutdown = Task { await model.shutdown() }
      try await eventually {
        FileManager.default.fileExists(atPath: base.appendingPathComponent("cancel").path)
      }
      checkTrue(model.managementBusy)
      try Data().write(to: base.appendingPathComponent("release"))
      await shutdown.value
      checkTrue(!model.managementBusy)
      checkTrue(!model.managementCanCancel)
      checkEqual(
        FileManager.default.fileExists(atPath: base.appendingPathComponent("committed").path),
        committedBeforeCancellation)
      checkEqual(
        model.managementOperation?.status, committedBeforeCancellation ? "completed" : "cancelled")
      let partial = ManagementOperation(
        schema: 1, id: id, phase: nil, status: "partial", committed: ["synthetic_configuration"],
        message: "Synthetic recovery instruction")
      model.managementOperation = partial
      model.inspection.update(.failure(ReportError.incompatible))
      checkTrue(model.inspection.isStale)
      checkEqual(model.visibleOperations.first?.id, id)
      checkEqual(model.visibleOperations.first?.committed, ["synthetic_configuration"])
      checkEqual(model.visibleOperations.first?.message, "Synthetic recovery instruction")
      var history = inspection
      history["operations"] = [["schema": 1, "id": id, "status": "running", "committed": []]]
      model.inspection.update(
        .success(try CoreDecoder.inspection(JSONSerialization.data(withJSONObject: history))))
      checkEqual(model.visibleOperations.count, 1)
      checkEqual(model.visibleOperations.first?.status, "partial")
    }
  }
  private func eventually(_ predicate: () -> Bool) async throws {
    let deadline = Date().addingTimeInterval(5)
    while !predicate() && Date() < deadline { try await Task.sleep(nanoseconds: 1_000_000) }
    checkTrue(predicate())
  }
}
