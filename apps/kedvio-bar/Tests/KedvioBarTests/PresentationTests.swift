import Foundation

struct PresentationTests {
  func testMenuRoutesSelectDestinationAndClearClient() {
    let navigation = AppNavigation()
    navigation.select(.integrations, client: "codex")
    checkEqual(navigation.section, .integrations)
    checkEqual(navigation.client, "codex")
    let first = navigation.requestID
    navigation.select(.integrations, client: "codex")
    checkTrue(first != navigation.requestID)
    checkEqual(navigation.client, "codex")
    navigation.select(.workspace)
    checkEqual(navigation.section, .workspace)
    checkNil(navigation.client)
    navigation.select(.integrations, client: "claude")
    navigation.select(.settings)
    checkNil(navigation.client)
  }

  func testClientGroupingPreservesMechanismsAndUncertainty() {
    func item(_ client: String, _ mechanism: String, _ state: ConfigurationState) -> CoreIntegration
    {
      CoreIntegration(
        client: client, mechanism: mechanism, status: state, enabled: nil,
        reason: "fixture", activity: nil, supportedActions: ["connect-mcp"], reconfigurable: false)
    }
    let source = [
      item("codex", "scoped_mcp", .configured),
      item("claude", "output_hook", .configured), item("codex", "managed_guidance", .unavailable),
      item("claude", "scoped_mcp", .drifted), item("future", "scoped_mcp", .notConfigured),
    ]
    let groups = ClientGroup.group(source)
    checkEqual(groups.map(\.client), ["claude", "codex", "future"])
    checkEqual(groups.flatMap(\.mechanisms).count, source.count)
    checkEqual(groups[0].summary, "Needs review")
    checkEqual(groups[1].summary, "Inspection incomplete")
    checkEqual(groups[1].configuredCount, 1)
    checkEqual(groups[2].summary, "Not configured")
    checkEqual(groups.flatMap(\.mechanisms).flatMap(\.supportedActions).count, source.count)
    checkTrue(groups.flatMap(\.mechanisms).allSatisfy { $0.activity == nil })
    checkTrue(ClientGroup.group([]).isEmpty)
  }
}
