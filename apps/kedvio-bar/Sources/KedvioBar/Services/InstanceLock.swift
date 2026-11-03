import Darwin
import Foundation

enum InstanceError: Error { case busy, unsafeStorage }

/// Held before the model starts, so a second launch cannot create another menu item or refresh job.
final class InstanceLock {
  private let descriptor: Int32
  private init(_ descriptor: Int32) { self.descriptor = descriptor }
  deinit { Darwin.close(descriptor) }

  static func acquire(identity: String, directory: URL? = nil)
    throws -> InstanceLock
  {
    guard !identity.isEmpty,
      identity.utf8.allSatisfy({
        (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) || $0 == 46
          || $0 == 45
      })
    else { throw InstanceError.unsafeStorage }
    let selectedDirectory = try directory ?? systemDirectory()
    let directoryDescriptor = Darwin.open(
      selectedDirectory.path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
    guard directoryDescriptor >= 0 else { throw InstanceError.unsafeStorage }
    defer { Darwin.close(directoryDescriptor) }
    var directoryMetadata = stat()
    guard fstat(directoryDescriptor, &directoryMetadata) == 0,
      directoryMetadata.st_uid == getuid(), directoryMetadata.st_mode & S_IFMT == S_IFDIR,
      directoryMetadata.st_mode & 0o022 == 0
    else { throw InstanceError.unsafeStorage }
    let name = "kedvio-instance-\(getuid())-\(identity).lock"
    let descriptor = Darwin.openat(
      directoryDescriptor, name, O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK, 0o600)
    guard descriptor >= 0 else { throw InstanceError.unsafeStorage }
    var metadata = stat()
    guard fstat(descriptor, &metadata) == 0, metadata.st_uid == getuid(),
      metadata.st_mode & S_IFMT == S_IFREG, metadata.st_mode & 0o077 == 0, metadata.st_nlink == 1
    else {
      Darwin.close(descriptor)
      throw InstanceError.unsafeStorage
    }
    guard flock(descriptor, LOCK_EX | LOCK_NB) == 0 else {
      let busy = errno == EWOULDBLOCK || errno == EAGAIN
      Darwin.close(descriptor)
      throw busy ? InstanceError.busy : InstanceError.unsafeStorage
    }
    return InstanceLock(descriptor)
  }

  /// Use the OS per-user cache namespace: even confstr's temp lookup can fall back to TMPDIR.
  /// Never fall back to a launch-selected path, which could admit another instance.
  private static func systemDirectory() throws -> URL {
    var buffer = [CChar](repeating: 0, count: Int(PATH_MAX))
    let needed = confstr(_CS_DARWIN_USER_CACHE_DIR, &buffer, buffer.count)
    guard needed > 1, needed <= buffer.count,
      let path = String(
        bytes: buffer.prefix(needed - 1).map { UInt8(bitPattern: $0) }, encoding: .utf8),
      path.hasPrefix("/")
    else { throw InstanceError.unsafeStorage }
    return URL(fileURLWithPath: path, isDirectory: true)
  }
}
