import AppKit
import SwiftUI

@MainActor
final class AppModel: ObservableObject {
  static let shared: AppModel = {
    let home = SyntheticProfile.home(
      identity: Bundle.main.bundleIdentifier, arguments: CommandLine.arguments)
    if CommandLine.arguments.contains("--test-home") && home == nil {
      fputs("Kedvio rejected an invalid synthetic profile.\n", stderr)
      exit(1)
    }
    return AppModel(
      managementHome: home,
      reportLoader: { executable, root in
        await ReportService(executable: executable, root: root, home: home).refresh()
      })
  }()
  @Published private(set) var executable: String
  @Published private(set) var root: String
  @Published private(set) var selectingConnection = false
  @Published private(set) var connectionError: String?
  private var connectionGeneration = UUID()
  private var connectionJob: Task<ConnectionSnapshot, Error>?
  private let connectionInspector: (ConnectionCandidate, URL?) async throws -> ConnectionSnapshot
  @Published var automaticRefresh: Bool {
    didSet {
      preferences.automaticRefresh = automaticRefresh
      configureRefreshTimer()
    }
  }
  @Published var showingWelcome: Bool
  @Published var ordinary = ReportOutcome<OrdinaryReport>()
  @Published var cache = ReportOutcome<CacheReport>()
  @Published var inspection = ReportOutcome<CoreInspection>()
  @Published var version: String?
  @Published var refreshing = false
  @Published var diagnostics: String?
  @Published var diagnosticBusy = false
  @Published var workspace: URL? { didSet { if workspace != oldValue { packSettingsChanged() } } }
  @Published var format: PackFormat = .xml {
    didSet { if format != oldValue { packSettingsChanged() } }
  }
  @Published var budget = "32000" { didSet { if budget != oldValue { packSettingsChanged() } } }
  @Published var artifact: StagedArtifact?
  @Published var packing = false
  @Published var exporting = false
  @Published var workspaceStatus: String?
  @Published var actionError: String?
  let packagedEngine: PackagedEngine?
  private var reviewService: ManagementService?
  @Published var mcpArtifactIds = "" {
    didSet {
      if mcpArtifactIds != oldValue {
        managementPreview = nil
        reviewService = nil
      }
    }
  }
  @Published var managementPreview: ManagementPreview?
  @Published var managementBusy = false
  @Published var managementOperation: ManagementOperation?
  @Published var managementStatus: String?
  var visibleOperations: [ManagementOperation] {
    let history = inspection.value?.operations ?? []
    guard let current = managementOperation else { return history }
    return [current] + history.filter { $0.id != current.id }
  }
  private var managementJob: Task<Void, Never>?
  private var activeManagement: (ManagementService, String, UUID)?
  var asleep = false
  private let managementHome: URL?
  private let preferences: Preferences
  private(set) var store: ArtifactStore?
  private var generation = UUID()
  private var packGeneration = UUID()
  private var reportJob: Task<Void, Never>?
  private var packJob: Task<Void, Never>?
  private var diagnosticJob: Task<Void, Never>?
  private var terminalJob: Task<Void, Never>?
  private var exportJob: Task<Void, Never>?
  private var exportControl: ExportControl?
  private var discardAfterExport = false
  private var refreshOnCompletion = false
  private var shuttingDown = false
  private var refreshTimer: Timer?
  private let reportLoader: (URL, URL) async -> ReportSnapshot

  init(
    preferences: Preferences = Preferences(), stagingBase: URL? = nil, managementHome: URL? = nil,
    packagedEngine: PackagedEngine? = PackagedEngine.load(),
    reportLoader: ((URL, URL) async -> ReportSnapshot)? = nil,
    connectionInspector: ((ConnectionCandidate, URL?) async throws -> ConnectionSnapshot)? = nil
  ) {
    self.preferences = preferences
    self.connectionInspector =
      connectionInspector ?? { candidate, home in
        try await ConnectionSelection().validate(candidate, home: home)
      }
    self.managementHome = managementHome
    self.packagedEngine = packagedEngine
    self.reportLoader =
      reportLoader ?? { executable, root in
        await ReportService(executable: executable, root: root, home: managementHome).refresh()
      }
    executable = preferences.executable
    root = preferences.root
    if !preferences.root.hasPrefix("/") {
      connectionError = ConnectionSelectionError.invalidPath.localizedDescription
    }
    automaticRefresh = preferences.automaticRefresh
    showingWelcome = !preferences.welcomeCompleted
    let staging =
      stagingBase
      ?? FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
      .appendingPathComponent(Bundle.main.bundleIdentifier ?? "com.kedvio.companion.dev")
      .appendingPathComponent("staging")
    store = try? ArtifactStore(base: staging)
    configureRefreshTimer()
    if automaticRefresh { refresh() }
  }

  private var grants: [String: ConnectionGrant] = [:]
  func grant(for client: String) -> ConnectionGrant {
    if let existing = grants[client] { return existing }
    let draft = ConnectionGrant()
    grants[client] = draft
    return draft
  }
  var welcomeWasCompleted: Bool { preferences.welcomeCompleted }
  func finishWelcome() {
    preferences.welcomeCompleted = true
    showingWelcome = false
  }
  func replayWelcome() { showingWelcome = true }

  var refreshScheduled: Bool { refreshTimer?.isValid == true }
  private func configureRefreshTimer() {
    refreshTimer?.invalidate()
    refreshTimer = nil
    guard automaticRefresh, !asleep, !shuttingDown else { return }
    refreshTimer = Timer.scheduledTimer(withTimeInterval: 60, repeats: true) { [weak self] _ in
      Task { @MainActor [weak self] in
        guard let self, self.automaticRefresh, !self.asleep, !self.shuttingDown else { return }
        self.refresh()
      }
    }
    refreshTimer?.tolerance = 6
  }

  var existingEngines: [URL] {
    EngineCandidates.discover(
      root: rootURL, home: managementHome ?? FileManager.default.homeDirectoryForCurrentUser)
  }
  func selectExistingEngine(_ url: URL) {
    selectConnection(executablePath: url.path, rootPath: root)
  }

  func selectConnection(executablePath: String, rootPath: String) {
    do {
      let candidate = try ConnectionCandidate(executablePath: executablePath, rootPath: rootPath)
      Task { await selectConnection(candidate) }
    } catch { connectionError = error.localizedDescription }
  }

  func selectConnection(_ candidate: ConnectionCandidate) async {
    guard !packing, !exporting, !managementBusy, !shuttingDown else {
      connectionError = "Wait for the current operation before changing the CLI connection."
      return
    }
    let request = UUID()
    connectionGeneration = request
    selectingConnection = true
    connectionError = nil
    connectionJob?.cancel()
    let inspector = connectionInspector
    let home = managementHome
    let job = Task { try await inspector(candidate, home) }
    connectionJob = job
    defer {
      if connectionGeneration == request {
        selectingConnection = false
        connectionJob = nil
      }
    }
    do {
      let snapshot = try await withTaskCancellationHandler {
        try await job.value
      } onCancel: {
        job.cancel()
      }
      guard connectionGeneration == request, !Task.isCancelled, !shuttingDown else { return }
      guard !packing, !exporting, !managementBusy else {
        throw CLIError.cancelled
      }
      try CoreConnection(executable: candidate.executable, root: candidate.root).validate(
        snapshot.inspection)
      guard snapshot.candidate == candidate else { throw ManagementError.mismatchedContext }
      commitConnection(snapshot)
    } catch {
      guard connectionGeneration == request, !shuttingDown else { return }
      connectionError =
        (error as? LocalizedError)?.errorDescription
        ?? "The proposed CLI connection could not be verified."
    }
  }

  private func commitConnection(_ snapshot: ConnectionSnapshot) {
    invalidate()
    executable = snapshot.candidate.executable.path
    root = snapshot.candidate.root.path
    preferences.executable = executable
    preferences.root = root
    inspection.update(.success(snapshot.inspection))
    version = snapshot.inspection.coreVersion
    connectionError = nil
    refresh()
  }
  var configured: Bool { executable.hasPrefix("/") && root.hasPrefix("/") }
  var busy: Bool { packing || exporting || managementBusy || selectingConnection }
  var managementCanCancel: Bool { activeManagement != nil }
  private var executableURL: URL { URL(fileURLWithPath: executable) }
  private var rootURL: URL { URL(fileURLWithPath: root) }

  func invalidate() {
    generation = UUID()
    packGeneration = UUID()
    reportJob?.cancel()
    refreshing = false
    refreshOnCompletion = false
    diagnosticBusy = false
    packJob?.cancel()
    diagnosticJob?.cancel()
    terminalJob?.cancel()
    ordinary = ReportOutcome()
    cache = ReportOutcome()
    inspection = ReportOutcome()
    version = nil
    managementPreview = nil
    reviewService = nil
    managementStatus = nil
    managementOperation = nil
    diagnostics = nil
    if exporting {
      exportControl?.cancel()
      discardAfterExport = true
    } else {
      discardArtifact()
    }
  }

  func refresh() {
    guard configured, !refreshing, !asleep, !shuttingDown else { return }
    refreshing = true
    let current = generation
    let executable = executableURL
    let root = rootURL
    reportJob = Task {
      let snapshot = await reportLoader(executable, root)
      guard current == generation else { return }
      if !Task.isCancelled {
        ordinary.update(snapshot.ordinary)
        cache.update(snapshot.cache)
        inspection.update(snapshot.inspection)
        version = snapshot.version
      }
      refreshing = false
      if refreshOnCompletion {
        refreshOnCompletion = false
        if automaticRefresh && !asleep { refresh() }
      }
    }
  }

  func sleep() {
    asleep = true
    configureRefreshTimer()
    reportJob?.cancel()
  }
  func wake() {
    asleep = false
    configureRefreshTimer()
    if automaticRefresh {
      if refreshing { refreshOnCompletion = true } else { refresh() }
    }
  }

  func runDiagnostics() {
    guard configured, !diagnosticBusy else { return }
    diagnosticBusy = true
    let current = generation
    let request = CLIRequest(
      executable: executableURL, arguments: ["doctor", "--json"], root: rootURL, deadline: 30,
      home: managementHome)
    diagnosticJob = Task {
      do {
        let result = try await CLIProcessRunner().run(request)
        let report = try JSONDecoder().decode(DoctorReport.self, from: result.stdout)
        if current == generation && !Task.isCancelled { diagnostics = report.summary }
      } catch {
        if current == generation && !Task.isCancelled {
          diagnostics = "Diagnostics unavailable. Check the selected CLI and root."
        }
      }
      diagnosticBusy = false
    }
  }

  func openDashboard() {
    guard configured, terminalJob == nil else { return }
    let request = CLIRequest(
      executable: URL(fileURLWithPath: "/usr/bin/osascript"),
      arguments: [
        "-e", TerminalLaunch.script, "--", executable, root,
        (managementHome ?? FileManager.default.homeDirectoryForCurrentUser).path,
      ], root: rootURL, deadline: 30)
    terminalJob = Task {
      do { _ = try await CLIProcessRunner().run(request) } catch {
        if !Task.isCancelled {
          actionError =
            "Terminal could not be opened. macOS may require permission for this action."
        }
      }
      terminalJob = nil
    }
  }

  func pack() {
    guard let store else {
      workspaceStatus =
        "Private staging is unavailable. Close other companion instances and relaunch."
      return
    }
    guard configured, !busy, let workspace, let budget = Int(budget), (1...524288).contains(budget)
    else {
      workspaceStatus = "Choose a workspace and CLI, and enter a positive budget (up to 524,288)."
      return
    }
    discardArtifact()
    packing = true
    workspaceStatus = "Packing workspace…"
    let request = PackRequest(
      executable: executableURL, root: rootURL, workspace: workspace, format: format, budget: budget
    )
    let current = packGeneration
    packJob = Task {
      do {
        let result = try await WorkspacePackService(store: store).pack(request)
        if current == packGeneration && !Task.isCancelled {
          artifact = result
          workspaceStatus = "Bundle ready · \(result.size.formatted()) bytes · redaction enabled"
        } else {
          try? store.discard(result.directory)
        }
      } catch {
        if current == packGeneration {
          workspaceStatus =
            Task.isCancelled
            ? "Cancelled. No destination changed."
            : (error as? LocalizedError)?.errorDescription
              ?? "Packing failed. No destination changed."
        }
      }
      packing = false
    }
  }

  func cancelPacking() {
    packJob?.cancel()
    discardArtifact()
  }
  private func packSettingsChanged() {
    packGeneration = UUID()
    packJob?.cancel()
    workspaceStatus = nil
    if exporting {
      exportControl?.cancel()
      discardAfterExport = true
    } else {
      discardArtifact()
    }
  }
  func cancelExport() { exportControl?.cancel() }
  func dismissWorkspace() {
    if exporting {
      discardAfterExport = true
      cancelExport()
    } else {
      cancelPacking()
    }
  }
  func discardArtifact() {
    if let artifact { try? store?.discard(artifact.directory) }
    artifact = nil
  }

  func copyBundle() {
    guard !busy, let artifact else { return }
    do {
      let data = try artifact.read()
      guard let text = String(data: data, encoding: .utf8) else { throw ArtifactError.invalid }
      NSPasteboard.general.clearContents()
      NSPasteboard.general.setString(text, forType: .string)
      workspaceStatus = "Complete bundle copied."
    } catch { workspaceStatus = "Bundle unavailable. Pack again before copying." }
  }

  func export(to destination: URL) {
    guard !busy, let artifact, let store else { return }
    exporting = true
    let control = ExportControl()
    exportControl = control
    exportJob = Task {
      do {
        try await Task.detached { try store.export(artifact, to: destination, control: control) }
          .value
        workspaceStatus = "Complete bundle exported."
      } catch {
        workspaceStatus =
          (error as? ArtifactError)?.errorDescription
          ?? "Export failed. The destination was not replaced."
      }
      exporting = false
      exportControl = nil
      if discardAfterExport {
        discardArtifact()
        discardAfterExport = false
      }
    }
  }

  func reviewIntegration(
    _ action: ManagementAction, client: String, roots: [URL] = [], clientExecutable: URL? = nil
  ) {
    guard !busy, let core = inspection.value, !inspection.isStale,
      core.managementAvailable,
      core.integrations.contains(where: {
        $0.client == client && $0.supportedActions.contains(action.rawValue)
      })
        || (action == .setupClient && core.managementActions?.contains("setup-client") == true
          && ["claude", "codex", "opencode"].contains(client))
    else { return }
    let service = ManagementService(
      connection: CoreConnection(executable: executableURL, root: rootURL), home: managementHome)
    let current = generation
    managementBusy = true
    managementStatus = "Preparing review…"
    managementJob = Task {
      do {
        let preview = try await service.plan(
          action, client: client, roots: roots,
          artifactIds: action == .connectMcp
            ? mcpArtifactIds.split(whereSeparator: { $0.isWhitespace || $0 == "," }).map(
              String.init) : [], clientExecutable: clientExecutable)
        if current == generation {
          reviewService = service
          managementPreview = preview
          managementStatus = nil
        }
      } catch {
        if current == generation { managementStatus = managementMessage(error) }
      }
      managementBusy = false
    }
  }

  func reviewEngineInstallation() {
    guard !busy, root.hasPrefix("/"), let seed = packagedEngine else { return }
    let service = ManagementService(
      connection: CoreConnection(executable: seed.executable, root: rootURL), home: managementHome)
    let current = generation
    managementBusy = true
    managementStatus = "Preparing engine installation review…"
    managementJob = Task {
      do {
        let preview = try await service.planInstallation(seed: seed.executable, sha256: seed.sha256)
        if current == generation {
          reviewService = service
          managementPreview = preview
          managementStatus = nil
        }
      } catch { if current == generation { managementStatus = managementMessage(error) } }
      managementBusy = false
    }
  }

  func reviewTerminalLink() {
    guard !busy, let core = inspection.value, !inspection.isStale,
      core.managementActions?.contains("link-terminal") == true
    else { return }
    let service = ManagementService(
      connection: CoreConnection(executable: executableURL, root: rootURL), home: managementHome)
    let home = (managementHome ?? FileManager.default.homeDirectoryForCurrentUser)
      .resolvingSymlinksInPath()
    let current = generation
    managementBusy = true
    managementJob = Task {
      do {
        let preview = try await service.planTerminalLink(
          destination: home.appendingPathComponent(".local/bin/kedvio"))
        if current == generation {
          reviewService = service
          managementPreview = preview
          managementStatus = nil
        }
      } catch { if current == generation { managementStatus = managementMessage(error) } }
      managementBusy = false
    }
  }

  func regenerateReview(_ preview: ManagementPreview) {
    guard !busy, managementPreview?.id == preview.id else { return }
    managementPreview = nil
    managementStatus = "Preparing a new review against the current connection…"
    switch preview.request.action {
    case .installCore: reviewEngineInstallation()
    case .linkTerminal: reviewTerminalLink()
    default:
      guard let client = preview.request.client else { return }
      mcpArtifactIds = (preview.request.artifactIds ?? []).joined(separator: " ")
      reviewIntegration(
        preview.request.action, client: client,
        roots: (preview.request.workspaceRoots ?? []).map { URL(fileURLWithPath: $0) },
        clientExecutable: preview.request.clientExecutable.map { URL(fileURLWithPath: $0) })
    }
    if !managementBusy {
      managementStatus = "The connection is no longer ready. Refresh and review the action again."
    }
  }

  func applyReviewedIntegration() {
    guard !busy, let preview = managementPreview else { return }
    let service =
      reviewService
      ?? ManagementService(
        connection: CoreConnection(executable: executableURL, root: rootURL), home: managementHome)
    let current = generation
    managementPreview = nil
    managementBusy = true
    activeManagement = (service, preview.id, current)
    managementStatus = "Applying reviewed changes. A commit already in progress will finish safely."
    managementJob = Task {
      var installedConnection: ConnectionSnapshot?
      do {
        let result = try await service.apply(preview)
        if current == generation { managementOperation = result }
        if result.status == "completed"
          && (preview.request.action == .installCore || preview.request.action == .installRelease)
        {
          let installed = service.connection.root.appendingPathComponent("bin/kedvio")
          let installedInspection = try await CoreConnection(
            executable: installed, root: service.connection.root, home: managementHome
          ).inspect()
          installedConnection = ConnectionSnapshot(
            candidate: ConnectionCandidate(executable: installed, root: service.connection.root),
            inspection: installedInspection)
        }
        if current == generation {
          switch result.status {
          case "completed":
            managementStatus = "Changes applied and verified. Measurement consent was not changed."
          case "cancelled": managementStatus = "Cancelled before changes began."
          case "partial":
            managementStatus =
              "Some changes may have committed. Refresh and inspect before making further changes."
          default: managementStatus = "Operation needs inspection before making further changes."
          }
        }
      } catch {
        if current == generation { managementStatus = managementMessage(error) }
      }
      activeManagement = nil
      managementBusy = false
      if current == generation {
        if let installedConnection {
          commitConnection(installedConnection)
          managementStatus =
            "Durable engine installed and connected. The CLI and configured integrations remain usable if you remove the app."
        }
        refresh()
      }
    }
  }

  func cancelManagement() async {
    guard let (service, id, current) = activeManagement else { return }
    do {
      let result = try await service.cancel(id)
      if current == generation && activeManagement?.1 == id
        && result.status == "cancellation_requested"
      {
        managementStatus = "Cancellation requested. Waiting for the core to finish or stop safely."
      }
    } catch {
      if current == generation && activeManagement?.1 == id {
        managementStatus = "Cancellation could not be confirmed. Waiting for the core result."
      }
    }
  }

  private func managementMessage(_ error: Error) -> String {
    (error as? ManagementError)?.localizedDescription
      ?? (error as? CLIError)?.localizedDescription
      ?? "The core response was incompatible. Refresh and inspect before making changes."
  }

  func shutdown() async {
    shuttingDown = true
    connectionGeneration = UUID()
    connectionJob?.cancel()
    selectingConnection = false
    refreshTimer?.invalidate()
    refreshOnCompletion = false
    reportJob?.cancel()
    packJob?.cancel()
    diagnosticJob?.cancel()
    terminalJob?.cancel()
    exportControl?.cancel()
    await cancelManagement()
    _ = await connectionJob?.result
    connectionJob = nil
    await managementJob?.value
    await reportJob?.value
    await packJob?.value
    await diagnosticJob?.value
    await terminalJob?.value
    await exportJob?.value
    store?.discardAll()
  }
}
