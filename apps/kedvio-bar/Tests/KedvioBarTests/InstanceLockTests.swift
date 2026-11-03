import Darwin
import Foundation

/// Cross-process checks use the production default namespace, not an injected directory.
struct InstanceLockTests {
  static func runProbeIfRequested() {
    let arguments = CommandLine.arguments
    guard arguments.count == 3, arguments[1] == "--instance-lock-probe" else { return }
    do {
      let lock = try InstanceLock.acquire(identity: arguments[2])
      FileHandle.standardOutput.write(Data("ready\n".utf8))
      _ = FileHandle.standardInput.readDataToEndOfFile()
      withExtendedLifetime(lock) {}
      exit(0)
    } catch InstanceError.busy {
      exit(23)
    } catch {
      exit(24)
    }
  }

  func testDefaultLockIgnoresLaunchEnvironment() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let identity = "com.kedvio.companion.test.lock.\(UUID().uuidString)"
    func process(_ name: String) throws -> Process {
      let home = base.appendingPathComponent(name)
      try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
      let process = Process()
      process.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
      process.arguments = ["--instance-lock-probe", identity]
      process.environment = [
        "HOME": home.path, "TMPDIR": home.path,
        "KEDVIO_ROOT": home.appendingPathComponent("state").path, "PATH": "/usr/bin:/bin",
      ]
      process.standardError = FileHandle.nullDevice
      return process
    }
    let first = try process("first")
    let input = Pipe()
    let output = Pipe()
    first.standardInput = input
    first.standardOutput = output
    try first.run()
    defer {
      try? input.fileHandleForWriting.close()
      if first.isRunning { first.terminate() }
      first.waitUntilExit()
    }
    // The probe's only output follows successful acquisition, avoiding a sleep-based race.
    checkEqual(output.fileHandleForReading.readData(ofLength: 6), Data("ready\n".utf8))
    let second = try process("second")
    second.standardInput = FileHandle.nullDevice
    second.standardOutput = FileHandle.nullDevice
    try second.run()
    second.waitUntilExit()
    checkEqual(second.terminationStatus, 23)
    try input.fileHandleForWriting.close()
    first.waitUntilExit()
    checkEqual(first.terminationStatus, 0)
    let replacement = try process("replacement")
    replacement.standardInput = FileHandle.nullDevice
    replacement.standardOutput = FileHandle.nullDevice
    try replacement.run()
    replacement.waitUntilExit()
    checkEqual(replacement.terminationStatus, 0)
  }

  func testUnsafeStorageRemainsRejected() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let directory = base.appendingPathComponent("locks")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let alias = base.appendingPathComponent("alias")
    try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: directory)
    checkThrows(try InstanceLock.acquire(identity: "test", directory: alias))
    try FileManager.default.setAttributes([.posixPermissions: 0o777], ofItemAtPath: directory.path)
    checkThrows(try InstanceLock.acquire(identity: "test", directory: directory))
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: directory.path)
    let foreign = base.appendingPathComponent("foreign")
    let bytes = Data("preserve".utf8)
    try bytes.write(to: foreign)
    let lock = directory.appendingPathComponent("kedvio-instance-\(getuid())-test.lock")
    try FileManager.default.createSymbolicLink(at: lock, withDestinationURL: foreign)
    checkThrows(try InstanceLock.acquire(identity: "test", directory: directory))
    checkEqual(try Data(contentsOf: foreign), bytes)
  }

}
