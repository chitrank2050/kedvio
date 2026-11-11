import Foundation

/// Parallel task windows must share one synchronized staging ownership boundary.
struct ArtifactConcurrencyTests {
  static func concurrentStageAndExport() throws {
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let store = try ArtifactStore(base: base.appendingPathComponent("staging"))
    defer { try? FileManager.default.removeItem(at: base) }
    let result = try store.stage(Data(repeating: 65, count: 64 * 1024))
    let failures = ConcurrentArtifactFailures()
    DispatchQueue.concurrentPerform(iterations: 40) { index in
      do {
        if index.isMultiple(of: 2) {
          let staged = try store.stage(Data("temporary".utf8))
          try store.discard(staged.directory)
        } else {
          let destination = base.appendingPathComponent("export-\(index)")
          try store.export(result, to: destination)
          if try Data(contentsOf: destination) != result.read() { failures.record() }
        }
      } catch { failures.record() }
    }
    checkEqual(failures.count, 0)
    try store.discard(result.directory)
  }
}
private final class ConcurrentArtifactFailures: @unchecked Sendable {
  private let lock = NSLock()
  private var value = 0
  var count: Int {
    lock.lock()
    defer { lock.unlock() }
    return value
  }
  func record() {
    lock.lock()
    defer { lock.unlock() }
    value += 1
  }
}
