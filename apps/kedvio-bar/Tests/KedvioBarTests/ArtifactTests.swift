import Foundation

final class ArtifactTests {
  func testArtifactCapsAndWriteFailurePreserveExistingFile() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    checkThrows(try store.stage(Data(repeating: 65, count: 2 * 1024 * 1024 + 1)))
    checkThrows(try store.stage(Data([0xff])))
    let artifact = try store.stage(Data("new".utf8))
    let directory = base.appendingPathComponent("read-only")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    let destination = directory.appendingPathComponent("existing")
    try Data("old".utf8).write(to: destination)
    try FileManager.default.setAttributes([.posixPermissions: 0o500], ofItemAtPath: directory.path)
    defer {
      try? FileManager.default.setAttributes(
        [.posixPermissions: 0o700], ofItemAtPath: directory.path)
    }
    checkThrows(try store.export(artifact, to: destination))
    checkEqual(try String(contentsOf: destination), "old")
  }
  func testExportCannotBeDeletedWithStaging() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    let artifact = try store.stage(Data("complete".utf8))
    checkThrows(
      try store.export(artifact, to: artifact.directory.appendingPathComponent("saved.txt")))
    let alias = base.appendingPathComponent("alias")
    try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: artifact.directory)
    checkThrows(try store.export(artifact, to: alias.appendingPathComponent("saved.txt")))
  }
  func testAtomicExportAndForeignCleanupProtection() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let store = try ArtifactStore(base: base.appendingPathComponent("owned"))
    let artifact = try store.stage(Data("complete content".utf8))
    let destination = base.appendingPathComponent("existing ' ; $.txt")
    try Data("old".utf8).write(to: destination)
    try store.export(artifact, to: destination)
    checkEqual(try String(contentsOf: destination), "complete content")
    checkThrows(try store.discard(base))
    checkTrue(FileManager.default.fileExists(atPath: destination.path))
  }

  func testExportRejectsSymlinkAndMissingArtifactPreservesDestination() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: base) }
    let store = try ArtifactStore(base: base.appendingPathComponent("owned"))
    let artifact = try store.stage(Data("new".utf8))
    let destination = base.appendingPathComponent("destination")
    try Data("old".utf8).write(to: destination)
    let link = base.appendingPathComponent("link")
    try FileManager.default.createSymbolicLink(at: link, withDestinationURL: destination)
    checkThrows(try store.export(artifact, to: link))
    try store.discard(artifact.directory)
    checkThrows(try store.export(artifact, to: destination))
    checkEqual(try String(contentsOf: destination), "old")
  }

  func testPreviewIsBoundedButExportIsComplete() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let store = try ArtifactStore(base: base)
    defer { try? FileManager.default.removeItem(at: base) }
    let data = Data(String(repeating: "abc", count: 30000).utf8)
    let artifact = try store.stage(data)
    checkLess(artifact.preview.utf8.count, data.count)
    checkEqual(try artifact.read(), data)
  }

  func testWorkspaceCannotContainState() throws {
    checkThrows(
      try WorkspacePackService.validate(
        workspace: URL(fileURLWithPath: "/tmp"),
        protected: [URL(fileURLWithPath: "/tmp/app-state")]))
    checkNoThrow(
      try WorkspacePackService.validate(
        workspace: URL(fileURLWithPath: "/tmp/workspace"),
        protected: [URL(fileURLWithPath: "/tmp/workspace-other")]))
  }

  func testCrashCleanupOnlyRecognizedEntries() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    var first: ArtifactStore? = try ArtifactStore(base: base)
    let artifact = try first!.stage(Data("synthetic".utf8))
    let foreign = base.appendingPathComponent("foreign")
    try FileManager.default.createDirectory(at: foreign, withIntermediateDirectories: false)
    checkThrows(try ArtifactStore(base: base))
    first = nil
    let second = try ArtifactStore(base: base)
    checkTrue(!FileManager.default.fileExists(atPath: artifact.directory.path))
    checkTrue(FileManager.default.fileExists(atPath: foreign.path))
    withExtendedLifetime(second) {}
  }

  func testCancellationBeforeCommitPreservesDestination() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    let artifact = try store.stage(Data("new".utf8))
    let destination = base.appendingPathComponent("existing")
    try Data("old".utf8).write(to: destination)
    let control = ExportControl()
    control.cancel()
    checkThrows(try store.export(artifact, to: destination, control: control))
    checkEqual(try String(contentsOf: destination), "old")
    let completed = ExportControl()
    try store.export(artifact, to: destination, control: completed)
    completed.cancel()
    checkTrue(completed.committed)
    checkEqual(try String(contentsOf: destination), "new")
  }
}
