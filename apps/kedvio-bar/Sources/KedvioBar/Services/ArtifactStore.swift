import Darwin
import Foundation

final class ArtifactStore {
  let base: URL
  private let ownershipLock = NSRecursiveLock()
  private var owned: Set<URL> = []
  private let lockFD: Int32
  private let owner: String
  init(base: URL) throws {
    self.base = base.standardizedFileURL
    if FileManager.default.fileExists(atPath: base.path),
      try base.resourceValues(forKeys: [.isSymbolicLinkKey]).isSymbolicLink == true
    {
      throw ArtifactError.invalid
    }
    try FileManager.default.createDirectory(
      at: base, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: base.path)
    let fd = open(
      base.appendingPathComponent(".lock").path, O_RDWR | O_CREAT | O_NOFOLLOW, S_IRUSR | S_IWUSR)
    guard fd >= 0 else { throw ArtifactError.invalid }
    guard flock(fd, LOCK_EX | LOCK_NB) == 0 else {
      close(fd)
      throw ArtifactError.invalid
    }
    lockFD = fd
    let marker = base.appendingPathComponent(".owner")
    do {
      if FileManager.default.fileExists(atPath: marker.path) {
        guard
          try marker.resourceValues(forKeys: [.isSymbolicLinkKey, .fileSizeKey]).isSymbolicLink
            != true,
          let size = try marker.resourceValues(forKeys: [.fileSizeKey]).fileSize, size < 100
        else { throw ArtifactError.invalid }
        owner = try String(contentsOf: marker)
        guard UUID(uuidString: owner) != nil else { throw ArtifactError.invalid }
      } else {
        let existing = try FileManager.default.contentsOfDirectory(atPath: base.path)
        guard existing.allSatisfy({ $0 == ".lock" }) else { throw ArtifactError.invalid }
        owner = UUID().uuidString
        try Self.privateWrite(Data(owner.utf8), to: marker)
      }
    } catch {
      close(fd)
      throw error
    }
    cleanupRecognized()
  }

  deinit { close(lockFD) }

  private func cleanupRecognized() {
    guard
      let entries = try? FileManager.default.contentsOfDirectory(
        at: base, includingPropertiesForKeys: [.isSymbolicLinkKey])
    else { return }
    for directory in entries {
      guard UUID(uuidString: directory.lastPathComponent) != nil,
        let properties = try? directory.resourceValues(forKeys: [
          .isSymbolicLinkKey, .isDirectoryKey,
        ]),
        properties.isSymbolicLink != true, properties.isDirectory == true,
        let names = try? FileManager.default.contentsOfDirectory(atPath: directory.path),
        Set(names).isSubset(of: Set([".owner", "bundle"])), names.contains(".owner")
      else { continue }
      let marker = directory.appendingPathComponent(".owner")
      guard let values = try? marker.resourceValues(forKeys: [.isSymbolicLinkKey, .fileSizeKey]),
        values.isSymbolicLink != true, values.fileSize == owner.utf8.count,
        (try? String(contentsOf: marker)) == owner
      else { continue }
      try? FileManager.default.removeItem(at: directory)
    }
  }

  func allocate() throws -> URL {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    let directory = base.appendingPathComponent(UUID().uuidString, isDirectory: true)
    try FileManager.default.createDirectory(
      at: directory, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    try Self.privateWrite(Data(owner.utf8), to: directory.appendingPathComponent(".owner"))
    owned.insert(directory)
    return directory
  }

  func stage(_ data: Data) throws -> StagedArtifact {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    guard data.count <= 2 * 1024 * 1024 else { throw ArtifactError.invalid }
    let directory = try allocate()
    do {
      let file = directory.appendingPathComponent("bundle")
      try Self.privateWrite(data, to: file)
      return try artifact(in: directory)
    } catch {
      try? discard(directory)
      throw error
    }
  }

  func artifact(in directory: URL) throws -> StagedArtifact {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    guard owned.contains(directory) else { throw ArtifactError.invalid }
    let file = directory.appendingPathComponent("bundle")
    let values = try file.resourceValues(forKeys: [
      .isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey,
    ])
    guard values.isRegularFile == true, values.isSymbolicLink != true,
      let size = values.fileSize, size <= 2 * 1024 * 1024
    else { throw ArtifactError.invalid }
    let data = try Data(contentsOf: file)
    guard String(data: data, encoding: .utf8) != nil else { throw ArtifactError.invalid }
    return StagedArtifact(
      directory: directory, file: file, size: size,
      preview: String(decoding: data.prefix(64 * 1024), as: UTF8.self))
  }

  func export(
    _ artifact: StagedArtifact, to destination: URL, control: ExportControl = ExportControl()
  ) throws {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    try control.check()
    // Resolve the existing parent first: Foundation may leave a symlink parent
    // unresolved when the destination leaf does not exist yet.
    let resolvedDestination = destination.deletingLastPathComponent().resolvingSymlinksInPath()
      .appendingPathComponent(destination.lastPathComponent).standardizedFileURL.pathComponents
    let staging = base.resolvingSymlinksInPath().standardizedFileURL.pathComponents
    guard !resolvedDestination.starts(with: staging) else { throw ArtifactError.exportFailed }
    guard owned.contains(artifact.directory), !destination.path.utf8.contains(0) else {
      throw ArtifactError.invalid
    }
    let data = try artifact.read()
    // A save panel has already obtained the user's concrete overwrite choice.
    if let values = try? destination.resourceValues(forKeys: [
      .isSymbolicLinkKey, .isRegularFileKey,
    ]),
      values.isSymbolicLink == true || values.isRegularFile == false
    {
      throw ArtifactError.exportFailed
    }
    let temporary = destination.deletingLastPathComponent().appendingPathComponent(
      ".kedvio-export-\(UUID().uuidString)")
    defer { try? FileManager.default.removeItem(at: temporary) }
    try Self.privateWrite(data, to: temporary)
    try control.commit {
      guard rename(temporary.path, destination.path) == 0 else { throw ArtifactError.exportFailed }
    }
  }

  func discard(_ directory: URL) throws {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    guard owned.contains(directory), directory.deletingLastPathComponent().path == base.path,
      (try directory.resourceValues(forKeys: [.isSymbolicLinkKey])).isSymbolicLink != true
    else { throw ArtifactError.invalid }
    try FileManager.default.removeItem(at: directory)
    owned.remove(directory)
  }

  func discardAll() {
    ownershipLock.lock()
    defer { ownershipLock.unlock() }
    for directory in owned { try? discard(directory) }
  }

  private static func privateWrite(_ data: Data, to url: URL) throws {
    let fd = open(url.path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, S_IRUSR | S_IWUSR)
    guard fd >= 0 else { throw ArtifactError.exportFailed }
    let handle = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
    defer { try? handle.close() }
    try handle.write(contentsOf: data)
    try handle.synchronize()
  }
}
