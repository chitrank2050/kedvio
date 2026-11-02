import Foundation

/// Serializes cancellation with the single destination replacement.
final class ExportControl: @unchecked Sendable {
  private let lock = NSLock()
  private var cancelled = false
  private var didCommit = false
  var committed: Bool {
    lock.lock()
    defer { lock.unlock() }
    return didCommit
  }
  func cancel() {
    lock.lock()
    defer { lock.unlock() }
    if !didCommit { cancelled = true }
  }
  func check() throws {
    lock.lock()
    defer { lock.unlock() }
    if cancelled { throw ArtifactError.exportCancelled }
  }
  func commit(_ action: () throws -> Void) throws {
    lock.lock()
    defer { lock.unlock() }
    if cancelled { throw ArtifactError.exportCancelled }
    try action()
    didCommit = true
  }
}
