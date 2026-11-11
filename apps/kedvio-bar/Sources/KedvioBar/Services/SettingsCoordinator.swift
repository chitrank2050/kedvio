import Combine
import Foundation

/// Passive settings reports never ingest transcripts; every mutation remains reviewed by core.
@MainActor
final class SettingsCoordinator: ObservableObject {
  @Published private(set) var measurement: MeasurementSettingsSnapshot?
  @Published private(set) var storage: StorageSnapshot?
  @Published private(set) var benchmark: BenchmarkSnapshot?
  @Published private(set) var loading = false
  @Published private(set) var benchmarking = false
  @Published private(set) var message: String?
  @Published private(set) var benchmarkMessage: String?
  @Published var sourceDrafts: [String: String] = [:]
  @Published var histories: [String: String] = [:]
  @Published var retentionDays = ""
  @Published var maxArtifactMb = ""
  @Published var before = ""
  @Published var removalClients: Set<String> = []
  private(set) var transcriptRefreshCalls = 0
  private let jobs = NativeJobs()
  private var generation = UUID()
  private var job: Task<Void, Never>?
  private var benchmarkJob: Task<Void, Never>?
  func enableRequest(client: String) -> MeasurementRequest? {
    guard ["claude", "codex"].contains(client), let path = sourceDrafts[client],
      path.hasPrefix("/"), !path.utf8.contains(0)
    else { return nil }
    let history = histories[client] ?? "new"
    guard ["new", "existing"].contains(history) else { return nil }
    return .enable(client: client, source: URL(fileURLWithPath: path), history: history)
  }
  func refreshRequest(client: String) -> MeasurementRequest? {
    guard case .enable(_, let path, _) = enableRequest(client: client) else { return nil }
    transcriptRefreshCalls += 1
    return .refresh(client: client, source: path)
  }
  func refresh(connection: CoreConnection) {
    job?.cancel()
    let current = generation
    loading = true
    message = nil
    job = jobs.start { [weak self] in
      let service = CoreQueryService(connection: connection)
      do {
        let measurement = try await service.measurementSettings()
        let storage = try await service.storage()
        guard let self, self.generation == current, !Task.isCancelled else { return }
        self.measurement = measurement
        self.storage = storage
        if self.retentionDays.isEmpty { self.retentionDays = String(storage.defaultRetentionDays) }
        if self.maxArtifactMb.isEmpty { self.maxArtifactMb = String(storage.defaultMaxMb) }
        for (client, snapshot) in [("claude", measurement.claude), ("codex", measurement.codex)] {
          if self.sourceDrafts[client] == nil { self.sourceDrafts[client] = snapshot.sourceRoot }
          if self.histories[client] == nil { self.histories[client] = snapshot.history ?? "new" }
        }
      } catch {
        guard let self, self.generation == current, !Task.isCancelled else { return }
        self.measurement = nil
        self.storage = nil
        self.message = "Settings could not be read: \(error.localizedDescription)"
      }
      if let self, current == self.generation { self.loading = false }
    }
  }
  func runBenchmark(connection: CoreConnection) {
    guard !benchmarking else { return }
    benchmarking = true
    benchmarkMessage = nil
    let current = generation
    benchmarkJob = jobs.start { [weak self] in
      do {
        let result = try await CoreQueryService(connection: connection).benchmark()
        guard let self, self.generation == current, !Task.isCancelled else { return }
        self.benchmark = result
      } catch {
        guard let self, self.generation == current, !Task.isCancelled else { return }
        self.benchmarkMessage = "Benchmark did not complete: \(error.localizedDescription)"
      }
      if let self, current == self.generation { self.benchmarking = false }
    }
  }
  func cancelBenchmark() {
    benchmarkJob?.cancel()
    benchmarkJob = nil
    benchmarking = false
    benchmarkMessage = "Benchmark cancelled."
  }
  func invalidate() {
    generation = UUID()
    job?.cancel()
    job = nil
    cancelBenchmark()
    loading = false
    measurement = nil
    storage = nil
    benchmark = nil
    message = nil
    retentionDays = ""
    maxArtifactMb = ""
    sourceDrafts = [:]
    histories = [:]
    removalClients = []
  }
  func shutdown() async {
    invalidate()
    await jobs.shutdown()
  }
  func waitForRefresh() async { await job?.value }
}
