import AppKit
import Combine
import Foundation

/// Explicit context drafts and staged results survive closing their task window.
@MainActor
final class ContextTaskCoordinator: ObservableObject {
  @Published var kind: AppTask = .outline { didSet { if kind != oldValue { invalidate() } } }
  @Published var path = "" { didSet { if path != oldValue { invalidate() } } }
  @Published var target = "" { didSet { if target != oldValue { invalidate() } } }
  @Published var budget = "500" { didSet { if budget != oldValue { invalidate() } } }
  @Published var artifactID = "" { didSet { if artifactID != oldValue { invalidate() } } }
  @Published var commitCount = "50" { didSet { if commitCount != oldValue { invalidate() } } }
  @Published var selectedRules: Set<String> = []
  @Published private(set) var result: StagedArtifact?
  @Published private(set) var learned: LearnedPreviewSnapshot?
  @Published private(set) var warnings: [String] = []
  @Published private(set) var busy = false
  @Published private(set) var message: String?
  private let jobs = NativeJobs()
  private var generation = UUID()
  private var job: Task<Void, Never>?
  private var store: ArtifactStore?
  private var discardAfterExport = false
  private var exportControl: ExportControl?
  private var exportJob: Task<Void, Never>?
  var activityChanged: () -> Void = {}
  @Published private(set) var exporting = false { didSet { activityChanged() } }
  var canRun: Bool {
    guard !busy && !exporting else { return false }
    if kind == .expand {
      return (8...64).contains(artifactID.utf8.count)
        && artifactID.utf8.allSatisfy {
          (48...57).contains($0) || (65...70).contains($0) || (97...102).contains($0)
        }
    }
    guard path.hasPrefix("/"), !path.utf8.contains(0) else { return false }
    switch kind {
    case .outline: return true
    case .map: return Int(budget).map { (1...262144).contains($0) } ?? false
    case .learn:
      return target.hasPrefix("/") && !target.utf8.contains(0)
        && (Int(commitCount).map { (1...200).contains($0) } ?? false)
    default: return false
    }
  }
  func invalidate() {
    if exporting {
      exportControl?.cancel()
      discardAfterExport = true
    }
    generation = UUID()
    job?.cancel()
    job = nil
    busy = false
    message = nil
    warnings = []
    learned = nil
    selectedRules = []
    if !exporting, let result { try? store?.discard(result.directory) }
    result = nil
  }
  func run(connection: CoreConnection, store: ArtifactStore?) {
    guard canRun, let store else { return }
    invalidate()
    self.store = store
    busy = true
    let current = generation
    let service = CoreQueryService(connection: connection)
    let kind = kind
    let path = path
    let target = target
    let artifactID = artifactID
    let tokens = Int(budget) ?? 0
    let commits = Int(commitCount) ?? 0
    job = jobs.start { [weak self] in
      do {
        let content: String
        let warnings: [String]
        var learned: LearnedPreviewSnapshot?
        switch kind {
        case .outline:
          let value = try await service.outline(path: URL(fileURLWithPath: path))
          content = value.content
          warnings = value.warnings
        case .map:
          let value = try await service.map(
            workspace: URL(fileURLWithPath: path), maxTokens: tokens)
          content = value.content
          warnings = value.warnings
        case .expand:
          let value = try await service.artifact(id: artifactID)
          content = value.content
          warnings = []
        case .learn:
          let value = try await service.learnedPreview(
            workspace: URL(fileURLWithPath: path), target: URL(fileURLWithPath: target),
            commitCount: commits)
          learned = value
          content = value.rules.map { $0.ruleText }.joined(separator: "\n\n")
          warnings = value.warnings
        default: throw ManagementError.incompatible
        }
        try Task.checkCancellation()
        guard let self, current == self.generation else { return }
        let staged = try store.stage(Data(content.utf8))
        self.result = staged
        self.learned = learned
        self.warnings = warnings
        self.message = "Preview ready. Nothing has been copied, exported or applied."
      } catch {
        guard let self, current == self.generation, !Task.isCancelled else { return }
        self.message = "The task could not complete: \(error.localizedDescription)"
      }
      if let self, current == self.generation { self.busy = false }
    }
  }
  func copy() {
    guard !busy, !exporting, let result else { return }
    do {
      let data = try result.read()
      NSPasteboard.general.clearContents()
      NSPasteboard.general.setString(String(decoding: data, as: UTF8.self), forType: .string)
      message = "Copied the complete result."
    } catch { message = "The staged result could not be read. Run the task again." }
  }
  func export(to destination: URL) {
    guard !busy, !exporting, let result, let store else { return }
    let control = ExportControl()
    exportControl = control
    exporting = true
    exportJob = Task {
      do {
        try await Task.detached { try store.export(result, to: destination, control: control) }
          .value
        message = "Exported the complete result."
      } catch {
        message =
          "Export did not complete. Existing destination content was preserved when replacement had not committed."
      }
      if discardAfterExport {
        try? store.discard(result.directory)
        discardAfterExport = false
      }
      exporting = false
      exportControl = nil
    }
  }
  func shutdown() async {
    invalidate()
    exportControl?.cancel()
    await jobs.shutdown()
    await exportJob?.value
  }
  func waitForCompletion() async { await job?.value }
}
