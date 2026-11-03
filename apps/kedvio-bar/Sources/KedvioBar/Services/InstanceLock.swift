import Darwin
import Foundation

enum InstanceError: Error { case busy, unsafeStorage }

/// Held before the model starts, so a second launch cannot create another menu item or refresh job.
final class InstanceLock {
  private let descriptor: Int32
  private init(_ descriptor: Int32) { self.descriptor = descriptor }
  deinit { Darwin.close(descriptor) }

  static func acquire(identity: String, directory: URL = FileManager.default.temporaryDirectory)
    throws -> InstanceLock
  {
    guard !identity.isEmpty,
      identity.utf8.allSatisfy({
        (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) || $0 == 46
          || $0 == 45
      })
    else { throw InstanceError.unsafeStorage }
    let path = directory.appendingPathComponent("kedvio-instance-\(getuid())-\(identity).lock").path
    let descriptor = Darwin.open(
      path, O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK, 0o600)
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
}
