import Combine
import Foundation

/// Installation drafts and explicit metadata requests remain separate from trusted preferences.
@MainActor
final class CLISetupCoordinator: ObservableObject {
  @Published var executableDraft: String
  @Published var rootDraft: String { didSet { if rootDraft != oldValue { invalidate() } } }
  @Published private(set) var release: CoreRelease?
  @Published private(set) var releaseRoot: URL?
  @Published private(set) var resolving = false
  @Published private(set) var message: String?
  private let jobs = NativeJobs()
  private var generation = UUID()
  private var job: Task<Void, Never>?
  private let loader: (PackagedEngine, URL, URL?) async throws -> CoreRelease

  init(
    executable: String = "", root: String = "",
    loader: @escaping (PackagedEngine, URL, URL?) async throws -> CoreRelease = {
      engine, root, home in
      try await CoreReleaseService(engine: engine, root: root, home: home).resolve()
    }
  ) {
    executableDraft = executable
    rootDraft = root
    self.loader = loader
  }
  func resolve(engine: PackagedEngine, home: URL?) {
    invalidate()
    let root: URL
    do {
      root = try ConnectionCandidate(executablePath: engine.executable.path, rootPath: rootDraft)
        .root
    } catch {
      message = error.localizedDescription
      return
    }
    resolving = true
    let current = generation
    let loader = loader
    job = jobs.start { [weak self] in
      do {
        let result = try await loader(engine, root, home)
        guard let self, current == self.generation, !Task.isCancelled else { return }
        self.release = result
        self.releaseRoot = root
      } catch {
        guard let self, current == self.generation, !Task.isCancelled else { return }
        self.message =
          "A compatible official release could not be retrieved or verified. Retry, choose an existing CLI, or review the verified bundled CLI. Nothing has been installed."
      }
      if let self, current == self.generation { self.resolving = false }
    }
  }
  func invalidate() {
    generation = UUID()
    job?.cancel()
    job = nil
    resolving = false
    release = nil
    releaseRoot = nil
    message = nil
  }
  func useConnection(_ candidate: ConnectionCandidate) {
    invalidate()
    executableDraft = candidate.executable.path
    rootDraft = candidate.root.path
  }
  func shutdown() async {
    invalidate()
    await jobs.shutdown()
  }
  func waitForResolution() async { await job?.value }
}
