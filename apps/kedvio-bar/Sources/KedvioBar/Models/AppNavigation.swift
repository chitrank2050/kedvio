import Combine
import Foundation

/// Routine destinations live in the menu panel; packing has a dedicated window.
enum AppSection: String, CaseIterable, Identifiable {
  /// Menu home; local results and connections.
  case overview = "Overview"
  /// Detailed local reports, presented inside the panel.
  case measurements = "Measurements"
  /// Client and mechanism configuration.
  case integrations = "Integrations"
  /// Optional workspace-packing tool.
  case pack = "Pack context…"
  case context = "Context"
  /// Manual diagnostics for the selected installation.
  case diagnostics = "Diagnostics"
  /// App-local preferences and connection settings.
  case settings = "Settings"
  var id: String { rawValue }
  var requiresWindow: Bool { self == .pack }
  var symbol: String {
    switch self {
    case .overview: return "house"
    case .measurements: return "chart.bar.xaxis"
    case .integrations: return "point.3.connected.trianglepath.dotted"
    case .pack: return "folder.badge.plus"
    case .context: return "doc.text.magnifyingglass"
    case .diagnostics: return "stethoscope"
    case .settings: return "gearshape"
    }
  }
}

/// Primary navigation is stable; reports and recovery remain contextual tasks.
enum AppDestination: String, CaseIterable, Identifiable {
  case home = "Home"
  case tools = "Tools"
  case context = "Context"
  case settings = "Settings"
  var id: String { rawValue }
  var symbol: String {
    switch self {
    case .home: return "house"
    case .tools: return "wrench.and.screwdriver"
    case .context: return "doc.text.magnifyingglass"
    case .settings: return "gearshape"
    }
  }
}

enum AppTask: String, Hashable {
  case diagnostics, measurements, pack, outline, map, expand, learn, benchmark
}

struct AppRoute: Equatable {
  var destination: AppDestination
  var task: AppTask? = nil
  var client: String? = nil
  var toolID: String? = nil
}

final class AppNavigation: ObservableObject {
  @MainActor static let shared = AppNavigation()
  @Published var setup = SetupSession()
  @Published private(set) var route = AppRoute(destination: .home)
  @Published var requestID = UUID()
  @Published var scrollAnchors: [AppDestination: String] = [:]
  private var pending: AppRoute?
  private var history: [AppRoute] = []
  var canGoBack: Bool {
    !history.isEmpty && (route.task != nil || route.client != nil || route.toolID != nil)
  }
  var client: String? { route.client }
  // Existing mechanism views share the same route while they migrate to task-oriented content.
  var section: AppSection? {
    if route.task == .diagnostics { return .diagnostics }
    if route.task == .measurements { return .measurements }
    if route.task == .pack { return .pack }
    switch route.destination {
    case .home: return .overview
    case .tools: return .integrations
    case .context: return .context
    case .settings: return .settings
    }
  }
  init(section: AppSection = .overview) { route = Self.route(for: section, client: nil) }
  @discardableResult
  func request(_ route: AppRoute, reviewActive: Bool) -> Bool {
    guard !reviewActive else {
      pending = route
      return false
    }
    if route.task != nil || route.client != nil || route.toolID != nil {
      history.append(self.route)
    } else {
      history.removeAll()
    }
    selectRoute(route)
    return true
  }
  @discardableResult
  func request(_ section: AppSection, client: String? = nil, reviewActive: Bool) -> Bool {
    var next = Self.route(for: section, client: client)
    if section == .diagnostics || section == .measurements { next.destination = route.destination }
    return request(next, reviewActive: reviewActive)
  }
  @discardableResult
  func resolveReview() -> Bool {
    guard let next = pending else { return false }
    pending = nil
    return request(next, reviewActive: false)
  }
  func select(_ section: AppSection, client: String? = nil) {
    history.removeAll()
    selectRoute(Self.route(for: section, client: client))
  }
  func goBack() {
    guard let previous = history.popLast() else { return }
    selectRoute(previous)
  }
  private func selectRoute(_ next: AppRoute) {
    route = next
    requestID = UUID()
  }
  private static func route(for section: AppSection, client: String?) -> AppRoute {
    switch section {
    case .overview: return AppRoute(destination: .home)
    case .integrations: return AppRoute(destination: .tools, client: client)
    case .context: return AppRoute(destination: .context)
    case .settings: return AppRoute(destination: .settings)
    case .diagnostics: return AppRoute(destination: .settings, task: .diagnostics)
    case .measurements: return AppRoute(destination: .home, task: .measurements)
    case .pack: return AppRoute(destination: .context, task: .pack)
    }
  }
}

/// App-owned setup progress survives closing the panel without implying configuration truth.
struct SetupSession {
  enum Step { case connection, client, capabilities, review, result }
  var step: Step = .connection
  var client: String?
  var selectedCapabilities: [String] = []
  var completedCapabilities: [String: String] = [:]
  var pendingCapability: String?
  var reviewID: String?
  var resumeAvailable = false
  var action: ManagementAction?
  var lastStatus: String?
  var remainingCapabilities: [String] {
    selectedCapabilities.filter { completedCapabilities[$0] == nil }
  }
  mutating func beginReview(capability: String, id: String, action: ManagementAction) {
    guard step == .capabilities || (step == .review && pendingCapability == capability),
      remainingCapabilities.contains(capability)
    else { return }
    pendingCapability = capability
    reviewID = id
    self.action = action
    lastStatus = nil
    step = .review
  }
  mutating func receiveOperation(id: String, status: String) {
    guard step == .review, id == reviewID,
      ["completed", "partial", "cancelled", "failed"].contains(status)
    else { return }
    lastStatus = status
    if status == "completed", let pendingCapability {
      completedCapabilities[pendingCapability] = id
    }
    step = .result
  }
  mutating func continueSelection() {
    reviewID = nil
    action = nil
    pendingCapability = nil
    lastStatus = nil
    step = .capabilities
  }
  mutating func restartIfCompleted(connected: Bool) {
    if step == .result && !remainingCapabilities.isEmpty {
      continueSelection()
      return
    }
    guard step == .result else { return }
    self = SetupSession()
    step = connected ? .client : .connection
  }
  private var connectionIdentity: [String]? = nil
  mutating func bindConnection(executable: String, root: String) {
    let identity = [executable, root]
    guard identity != connectionIdentity else { return }
    self = SetupSession()
    connectionIdentity = identity
    step = executable.hasPrefix("/") && root.hasPrefix("/") ? .client : .connection
  }
  mutating func invalidateReview() {
    reviewID = nil
    action = nil
    pendingCapability = nil
    if step == .review || step == .result { step = .capabilities }
  }
}

/// A client's unfinished access draft survives navigation without applying configuration.
final class ConnectionGrant: ObservableObject {
  @Published var roots: [URL] = []
  @Published var artifactIds = ""
}
