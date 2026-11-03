import Foundation

/// Presentation groups preserve every independently inspected mechanism and its actions.
struct ClientGroup: Identifiable {
  let client: String
  let mechanisms: [CoreIntegration]
  var id: String { client }
  var title: String { mechanisms.first?.title ?? client }
  var configuredCount: Int { mechanisms.filter { $0.status == .configured }.count }
  var needsReview: Bool { mechanisms.contains { $0.status == .drifted } }
  var unavailable: Bool { mechanisms.contains { $0.status == .unavailable } }
  var summary: String {
    if needsReview { return "Needs review" }
    if unavailable { return "Inspection incomplete" }
    if configuredCount == 0 { return "Not configured" }
    if configuredCount == mechanisms.count { return "Configured" }
    return "\(configuredCount) of \(mechanisms.count) configured"
  }
  static func group(_ integrations: [CoreIntegration]) -> [ClientGroup] {
    let order = ["claude", "codex", "opencode", "vscode", "antigravity"]
    let grouped = Dictionary(grouping: integrations, by: \.client)
    return grouped.keys.sorted {
      let left = order.firstIndex(of: $0) ?? order.count
      let right = order.firstIndex(of: $1) ?? order.count
      return left == right ? $0 < $1 : left < right
    }.map { ClientGroup(client: $0, mechanisms: grouped[$0] ?? []) }
  }
}
