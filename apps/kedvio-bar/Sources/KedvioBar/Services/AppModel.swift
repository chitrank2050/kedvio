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
  private var connectionInspections: [UUID: Task<ConnectionSnapshot, Error>] = [:]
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
  let tools = ToolsCoordinator()
  let settings = SettingsCoordinator()
  private var contextJobs: [AppTask: ContextTaskCoordinator] = [:]
  func supportsContext(_ kind: AppTask) -> Bool {
    let action: String
    switch kind {
    case .outline: action = "query-outline"
    case .map: action = "query-map"
    case .expand: action = "query-artifact"
    case .learn: action = "query-learn-preview"
    default: return false
    }
    return inspection.value?.managementActions?.contains(action) == true && !inspection.isStale
  }
  func contextTask(_ kind: AppTask) -> ContextTaskCoordinator {
    if let existing = contextJobs[kind] { return existing }
    let coordinator = ContextTaskCoordinator()
    coordinator.kind = kind
    coordinator.activityChanged = { [weak self] in self?.objectWillChange.send() }
    contextJobs[kind] = coordinator
    return coordinator
  }
  let cliSetup: CLISetupCoordinator
  let packagedEngine: PackagedEngine?
  private var reviewService: ManagementService?
  private var reviewIntent: NativeManagementRequest?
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
  private let jobs = NativeJobs()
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
    self.cliSetup = CLISetupCoordinator(executable: preferences.executable, root: preferences.root)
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
    guard !packing, !exporting, !managementBusy,
      !contextJobs.values.contains(where: { $0.exporting }), !shuttingDown
    else {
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
    connectionInspections[request] = job
    defer {
      connectionInspections.removeValue(forKey: request)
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
      guard !packing, !exporting, !managementBusy,
        !contextJobs.values.contains(where: { $0.exporting })
      else {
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
    cliSetup.useConnection(snapshot.candidate)
    inspection.update(.success(snapshot.inspection))
    version = snapshot.inspection.coreVersion
    connectionError = nil
    refresh()
  }
  var currentConnection: CoreConnection {
    CoreConnection(executable: executableURL, root: rootURL, home: managementHome)
  }
  var configured: Bool { executable.hasPrefix("/") && root.hasPrefix("/") }
  var busy: Bool {
    shuttingDown || packing || exporting || managementBusy || selectingConnection
      || contextJobs.values.contains { $0.exporting }
  }
  var managementCanCancel: Bool { activeManagement != nil }
  private var executableURL: URL { URL(fileURLWithPath: executable) }
  private var rootURL: URL { URL(fileURLWithPath: root) }

  func invalidate() {
    settings.invalidate()
    for coordinator in contextJobs.values { coordinator.invalidate() }
    generation = UUID()
    tools.invalidate()
    cliSetup.invalidate()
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
    reviewIntent = nil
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
    reportJob = jobs.start { [self] in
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
    diagnosticJob = jobs.start { [self] in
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
    terminalJob = jobs.start { [self] in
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
    packJob = jobs.start { [self] in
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
    exportJob = jobs.start { [self] in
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

  func reviewRequest(_ intent: NativeManagementRequest, service override: ManagementService? = nil)
  {
    guard !busy, !shuttingDown else { return }
    if override == nil {
      guard let core = inspection.value, !inspection.isStale, core.managementAvailable,
        core.managementActions?.contains(intent.action.rawValue) == true
          || core.integrations.contains(where: {
            $0.client == intent.client && $0.supportedActions.contains(intent.action.rawValue)
          })
      else {
        managementStatus =
          "This CLI does not currently advertise that action. Refresh or choose a compatible CLI in Settings."
        return
      }
    } else if intent.action != .installCore && intent.action != .installRelease {
      return
    }
    let service = override ?? ManagementService(connection: currentConnection)
    let current = generation
    managementBusy = true
    managementStatus = "Preparing the exact changes for review…"
    managementJob = jobs.start { [self] in
      do {
        let preview = try await service.plan(intent)
        if current == generation {
          reviewService = service
          reviewIntent = intent
          managementPreview = preview
          managementStatus = nil
        }
      } catch { if current == generation { managementStatus = managementMessage(error) } }
      if current == generation { managementBusy = false }
    }
  }

  func reviewIntegration(
    _ action: ManagementAction, client: String, roots: [URL] = [], clientExecutable: URL? = nil
  ) {
    switch action {
    case .enableOptimizer: reviewRequest(.optimizer(client: client, enabled: true))
    case .disableOptimizer: reviewRequest(.optimizer(client: client, enabled: false))
    case .connectMcp:
      reviewRequest(
        .connectMcp(
          client: client, roots: roots,
          artifacts: mcpArtifactIds.split(whereSeparator: { $0.isWhitespace || $0 == "," }).map(
            String.init)))
    case .disconnectMcp: reviewRequest(.disconnectMcp(client: client))
    case .setupClient: reviewRequest(.setupClient(client: client, executable: clientExecutable))
    default:
      managementStatus = "Choose this action from its corresponding tool or settings control."
    }
  }

  func reviewEngineInstallation(rootPath: String? = nil) {
    guard !busy, let seed = packagedEngine else { return }
    do {
      let candidate = try ConnectionCandidate(
        executablePath: seed.executable.path, rootPath: rootPath ?? root)
      let service = ManagementService(
        connection: CoreConnection(
          executable: candidate.executable, root: candidate.root, home: managementHome),
        home: managementHome, bootstrapEngine: seed)
      reviewRequest(
        .installSeed(executable: seed.executable, sha256: seed.sha256), service: service)
    } catch { managementStatus = error.localizedDescription }
  }

  func reviewReleaseInstallation(_ release: CoreRelease, root: URL) {
    guard let seed = packagedEngine, !busy else { return }
    let service = ManagementService(
      connection: CoreConnection(executable: seed.executable, root: root, home: managementHome),
      home: managementHome, bootstrapEngine: seed)
    reviewRequest(.installRelease(selectionID: release.id), service: service)
  }

  func reviewTerminalLink() {
    let home = managementHome ?? FileManager.default.homeDirectoryForCurrentUser
    reviewRequest(.terminalLink(destination: home.appendingPathComponent(".local/bin/kedvio")))
  }

  func regenerateReview(_ preview: ManagementPreview) {
    guard !busy, managementPreview?.id == preview.id, let intent = reviewIntent,
      let service = reviewService
    else { return }
    managementPreview = nil
    reviewRequest(
      intent, service: [.installCore, .installRelease].contains(intent.action) ? service : nil)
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
    managementJob = jobs.start { [self] in
      let monitor = Task { [weak self] in
        while !Task.isCancelled {
          do {
            try await Task.sleep(nanoseconds: 500_000_000)
            let operation = try await service.operation(preview.id)
            guard let self, current == self.generation, !Task.isCancelled else { return }
            self.managementOperation = operation
            if !operation.terminal, let phase = operation.phase {
              self.managementStatus =
                "Core stage: " + phase.replacingOccurrences(of: "_", with: " ")
            }
          } catch {
            if Task.isCancelled { return }
            // The durable operation may not exist until Apply begins; its final reply is authoritative.
          }
        }
      }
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
            managementStatus = "Changes applied and verified."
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
      monitor.cancel()
      await monitor.value
      activeManagement = nil
      managementBusy = false
      tools.invalidate(clear: false)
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
    await settings.shutdown()
    await tools.shutdown()
    await cliSetup.shutdown()
    for coordinator in contextJobs.values { await coordinator.shutdown() }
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
    for pending in connectionInspections.values { pending.cancel() }
    let inspections = Array(connectionInspections.values)
    for pending in inspections { _ = await pending.result }
    await jobs.shutdown()
    store?.discardAll()
  }
}
