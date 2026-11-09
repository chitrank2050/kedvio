import Combine
import Foundation

/// Destinations shared by the main window and menu shortcuts.
enum AppSection: String, CaseIterable, Identifiable {
  /// Main window home; local results and connections.
  case overview = "Overview"
  /// Client and mechanism configuration.
  case integrations = "Integrations"
  /// Optional workspace-packing tool.
  case pack = "Pack context…"
  /// Manual diagnostics for the selected installation.
  case diagnostics = "Diagnostics"
  /// App-local preferences and connection settings.
  case settings = "Settings"
  var id: String { rawValue }
  var symbol: String {
    switch self {
    case .overview: return "house"
    case .integrations: return "point.3.connected.trianglepath.dotted"
    case .pack: return "folder.badge.plus"
    case .diagnostics: return "stethoscope"
    case .settings: return "gearshape"
    }
  }
  /// Primary destinations appear in the main sidebar list.
  var isPrimary: Bool {
    switch self {
    case .overview, .integrations: return true
    case .pack, .diagnostics, .settings: return false
    }
  }
}

final class AppNavigation: ObservableObject {
  @Published var setup = SetupSession()
  private var pending: (AppSection, String?)?
  @Published var section: AppSection?
  @Published var requestID = UUID()
  @Published var client: String?
  init(section: AppSection = .overview) { self.section = section }
  @discardableResult
  func request(_ section: AppSection, client: String? = nil, reviewActive: Bool) -> Bool {
    guard !reviewActive else {
      pending = (section, client)
      return false
    }
    select(section, client: client)
    return true
  }
  @discardableResult
  func resolveReview() -> Bool {
    guard let route = pending else { return false }
    pending = nil
    select(route.0, client: route.1)
    return true
  }
  func select(_ section: AppSection, client: String? = nil) {
    self.client = section == .integrations ? client : nil
    self.section = section
    requestID = UUID()
  }
}

/// Window-owned setup progress never substitutes for core configuration truth.
struct SetupSession {
  enum Step { case connection, client, mechanism, result }
  var step: Step = .connection
  var client: String?
  var reviewID: String?
  var resumeAvailable = false
  var action: ManagementAction?
  mutating func receiveOperation(id: String, status: String) {
    guard step == .mechanism, id == reviewID, status == "completed" else { return }
    step = .result
  }
  mutating func restartIfCompleted(connected: Bool) {
    guard step == .result else { return }
    self = SetupSession()
    step = connected ? .client : .connection
  }
  mutating func invalidateReview() {
    reviewID = nil
    action = nil
    if step == .result { step = .mechanism }
  }
}

/// A client's unfinished access draft survives navigation without applying configuration.
final class ConnectionGrant: ObservableObject {
  @Published var roots: [URL] = []
  @Published var artifactIds = ""
}
