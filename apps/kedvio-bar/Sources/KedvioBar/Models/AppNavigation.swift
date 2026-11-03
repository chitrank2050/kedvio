import Combine
import Foundation

enum AppSection: String, CaseIterable, Identifiable {
  case dashboard = "Overview"
  case integrations = "Integrations"
  case workspace = "Workspace"
  case diagnostics = "Diagnostics"
  case settings = "Settings"
  var id: String { rawValue }
  var symbol: String {
    switch self {
    case .dashboard: return "house"
    case .integrations: return "point.3.connected.trianglepath.dotted"
    case .workspace: return "folder"
    case .diagnostics: return "stethoscope"
    case .settings: return "gearshape"
    }
  }
}

final class AppNavigation: ObservableObject {
  @Published var section: AppSection?
  @Published var requestID = UUID()
  @Published var client: String?
  init(section: AppSection = .dashboard) { self.section = section }
  func select(_ section: AppSection, client: String? = nil) {
    self.client = section == .integrations ? client : nil
    self.section = section
    requestID = UUID()
  }
}
