import Combine
import Foundation

/// App-owned discovery and drafts survive panel dismissal without duplicating core state.
@MainActor
final class ToolsCoordinator: ObservableObject {
  @Published private(set) var snapshot: ToolsSnapshot?
  @Published private(set) var loading = false
  @Published private(set) var message: String?
  @Published private(set) var stale = false
  @Published var clientExecutables: [String: String] = [:]
  private var drafts: [String: ToolActionDraft] = [:]
  func draft(for tool: String) -> ToolActionDraft {
    if let draft = drafts[tool] { return draft }
    let draft = ToolActionDraft()
    drafts[tool] = draft
    return draft
  }
  private var connection: CoreConnection?
  private let jobs = NativeJobs()
  private var generation = UUID()
  private var job: Task<Void, Never>?
  private let loader: (CoreConnection) async throws -> ToolsSnapshot

  init(
    loader: @escaping (CoreConnection) async throws -> ToolsSnapshot = {
      try await CoreQueryService(connection: $0).tools()
    }
  ) { self.loader = loader }

  func refresh(_ connection: CoreConnection) {
    let changed =
      self.connection.map {
        $0.executable != connection.executable || $0.root != connection.root
          || $0.home != connection.home
      } ?? true
    invalidate(clear: changed)
    self.connection = connection
    loading = true
    stale = snapshot != nil
    let current = generation
    let loader = loader
    job = jobs.start { [weak self] in
      do {
        let result = try await loader(connection)
        guard let self, current == self.generation, !Task.isCancelled else { return }
        self.snapshot = result
        self.stale = false
        self.message = nil
      } catch {
        guard let self, current == self.generation, !Task.isCancelled else { return }
        self.message =
          "Tool discovery could not be read. Refresh, or check the selected CLI's capabilities in Settings."
      }
      if let self, current == self.generation { self.loading = false }
    }
  }
  func invalidate(clear: Bool = true) {
    generation = UUID()
    job?.cancel()
    job = nil
    loading = false
    message = nil
    stale = snapshot != nil
    if clear {
      snapshot = nil
      drafts.removeAll()
      stale = false
    }
  }
  func shutdown() async {
    invalidate()
    await jobs.shutdown()
  }
  func waitForRefresh() async { await job?.value }
}

@MainActor
final class ToolActionDraft: ObservableObject {
  @Published var clients: Set<String> = []
}
