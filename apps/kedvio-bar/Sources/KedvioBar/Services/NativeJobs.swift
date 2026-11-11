import Foundation

/// Retains cancelled work until its subprocess cleanup has finished, including superseded jobs.
@MainActor
final class NativeJobs {
  private var closing = false
  private var tasks: [UUID: Task<Void, Never>] = [:]
  func start(_ body: @escaping @MainActor () async -> Void) -> Task<Void, Never> {
    guard !closing else { return Task {} }
    let id = UUID()
    let task = Task { [weak self] in
      await body()
      self?.tasks.removeValue(forKey: id)
    }
    tasks[id] = task
    return task
  }
  func shutdown() async {
    closing = true
    let pending = Array(tasks.values)
    for task in pending { task.cancel() }
    for task in pending { await task.value }
  }
}
