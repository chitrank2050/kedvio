import CryptoKit
import Foundation

final class CoreReleaseTests {
  func testChangedBootstrapIsNotExecuted() async throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let marker = base.appendingPathComponent("executed")
    let executable = base.appendingPathComponent("kedvio")
    let original = Data("#!/bin/sh\nexit 0\n".utf8)
    try original.write(to: executable)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: executable.path)
    let engine = PackagedEngine(
      executable: executable,
      sha256: SHA256.hash(data: original).map { String(format: "%02x", $0) }.joined(),
      version: "synthetic")
    let quoted = "'" + marker.path.replacingOccurrences(of: "'", with: "'\\''") + "'"
    try Data("#!/bin/sh\n/usr/bin/touch \(quoted)\n".utf8).write(to: executable)
    do {
      _ = try await CoreReleaseService(
        engine: engine, root: base.appendingPathComponent("state"), home: base
      ).resolve()
      checkFailure("Changed packaged executable must be rejected")
    } catch {}
    checkTrue(!FileManager.default.fileExists(atPath: marker.path))
    checkTrue(!FileManager.default.fileExists(atPath: base.appendingPathComponent("state").path))
  }

  func testReleaseSelectionIsBoundedAndRootBound() throws {
    let root = URL(fileURLWithPath: "/synthetic/state")
    let json = """
      {"schema":1,"id":"0123456789abcdef0123456789abcdef","version":"0.3.2","target":"aarch64-apple-darwin","archive_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","archive_bytes":null,"destination":"/synthetic/state/bin/kedvio","expires_at":1900}
      """
    let selection = try CoreRelease.decode(Data(json.utf8), root: root, now: 1000)
    checkEqual(selection.version, "0.3.2")
    checkNil(selection.archiveBytes)
    let operation = try CoreDecoder.operation(
      Data(
        "{\"schema\":1,\"id\":\"0123456789abcdef0123456789abcdef\",\"status\":\"running\",\"phase\":\"prepare\",\"committed\":[],\"message\":null}"
          .utf8))
    checkEqual(operation.status, "running")
    checkEqual(operation.phase, "prepare")
    for invalid in [
      json.replacingOccurrences(of: "\"schema\":1", with: "\"schema\":2"),
      json.replacingOccurrences(of: "aarch64-apple-darwin", with: "x86_64-apple-darwin"),
      json.replacingOccurrences(of: "1900", with: "999"),
      json.replacingOccurrences(of: "1900", with: "1901"),
      json.replacingOccurrences(of: "\"archive_bytes\":null", with: "\"archive_bytes\":104857601"),
      json.replacingOccurrences(of: "state/bin/kedvio", with: "other/bin/kedvio"),
    ] {
      checkThrows(try CoreRelease.decode(Data(invalid.utf8), root: root, now: 1000))
    }
    do {
      _ = try CoreRelease.decode(
        Data(
          "{\"schema\":1,\"error\":{\"code\":\"release_unavailable\",\"message\":\"unavailable\"}}"
            .utf8), root: root, now: 1000)
      checkFailure("Unavailable releases must not produce an installable selection")
    } catch ManagementError.backend(let code) {
      checkEqual(code, "release_unavailable")
    }
  }
}
