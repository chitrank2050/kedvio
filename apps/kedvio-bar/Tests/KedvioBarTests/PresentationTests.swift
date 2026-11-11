import Foundation
import SwiftUI

struct PresentationTests {
  @MainActor
  func testMenuFitsARealWindowInsteadOfCollapsing() async throws {
    let suite = "com.kedvio.companion.test.menu.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing preferences")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let model = AppModel(
      preferences: Preferences(defaults: defaults), stagingBase: base, packagedEngine: nil)
    let desktop = MenuPanelLayout(available: CGSize(width: 1440, height: 900))
    checkEqual(desktop.size, CGSize(width: 620, height: 640))
    checkTrue(!desktop.usesGrid)
    let rail = NSHostingView(
      rootView: PanelNavigationView(destination: .home, navigate: { _ in }))
    checkLess(rail.fittingSize.height, 561)
    let constrained = MenuPanelLayout(available: CGSize(width: 540, height: 480))
    checkEqual(constrained.size, CGSize(width: 508, height: 448))
    checkTrue(constrained.usesGrid)
    let short = MenuPanelLayout(available: CGSize(width: 1440, height: 480))
    checkTrue(!short.usesGrid)
    let tiny = MenuPanelLayout(available: CGSize(width: 300, height: 200))
    checkLess(tiny.size.width, 300)
    checkLess(tiny.size.height, 200)
    model.finishWelcome()
    let navigation = AppNavigation()
    for section in [AppSection.overview, .measurements, .settings, .integrations, .diagnostics] {
      navigation.select(section)
      let panel = NSHostingView(
        rootView: MenuRootView(
          model: model, navigation: navigation, availableScreen: CGSize(width: 1440, height: 900)))
      checkEqual(Int(panel.fittingSize.width), 620)
      checkEqual(Int(panel.fittingSize.height), 640)
      let compact = NSHostingView(
        rootView: MenuRootView(
          model: model, navigation: navigation,
          availableScreen: CGSize(width: 540, height: 480)))
      checkEqual(Int(compact.fittingSize.width), 508)
      checkEqual(Int(compact.fittingSize.height), 448)

    }
    navigation.setup.client = "codex"
    navigation.setup.step = .capabilities
    let reopened = NSHostingView(
      rootView: MenuRootView(
        model: model, navigation: navigation, availableScreen: CGSize(width: 1440, height: 900)))
    checkEqual(Int(reopened.fittingSize.width), 620)
    checkEqual(navigation.setup.client, "codex")
    checkEqual(navigation.setup.step, .capabilities)
    await model.shutdown()
  }

  @MainActor
  func testWelcomeProgressIsLocalAndReplayable() async throws {
    let suite = "com.kedvio.companion.test.welcome.\(UUID().uuidString)"
    guard let defaults = UserDefaults(suiteName: suite) else {
      checkFailure("Missing preferences")
      return
    }
    defer { defaults.removePersistentDomain(forName: suite) }
    let base = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: base) }
    let preferences = Preferences(defaults: defaults)
    preferences.executable = "/trusted/kedvio"
    preferences.root = base.path
    let model = AppModel(preferences: preferences, stagingBase: base, packagedEngine: nil)
    checkTrue(model.showingWelcome)
    model.finishWelcome()
    checkTrue(!model.showingWelcome)
    checkTrue(preferences.welcomeCompleted)
    model.replayWelcome()
    checkTrue(model.showingWelcome)
    checkTrue(preferences.welcomeCompleted)
    model.finishWelcome()
    let restored = AppModel(preferences: preferences, stagingBase: base, packagedEngine: nil)
    checkTrue(!restored.showingWelcome)
    checkEqual(preferences.executable, "/trusted/kedvio")
    checkEqual(preferences.root, base.path)
    checkTrue(!preferences.automaticRefresh)
    checkNil(model.managementPreview)
    checkNil(model.managementOperation)
    checkTrue(!model.refreshScheduled)
    await model.shutdown()
    await restored.shutdown()
  }

  func testEmptyResultsKeepKnownZeroAndCacheRecords() {
    func ordinary(_ status: String, tokens: UInt64? = nil, events: UInt64 = 0) -> OrdinaryReport {
      OrdinaryReport(
        ledgerStatus: status, eventCount: events, estimatedTokens: tokens,
        estimatedUSD: nil, costPerMillion: nil, measuredInput: nil, measuredOutput: nil)
    }
    func cache(
      _ status: String = "not_enabled", share: Double? = nil, partial: Bool = false,
      accepted: UInt64 = 0, rejected: UInt64 = 0
    ) -> CacheReport {
      let observation = Observations(
        schema: 1, enabled: status == "enabled",
        counts: Counts(input: nil, read: nil, write: nil, output: nil), accepted: accepted,
        coveredInput: 0, coveredRead: 0, refreshedAt: nil,
        coverage: Coverage(
          rejected: rejected, unsupported: 0, oversized: 0, partial: 0,
          uncertain: 0, skipped: 0, backlog: 0))
      return CacheReport(
        schema: 1, metric: "covered_cache_read_input_token_share",
        clients: [
          CacheClient(
            client: "codex", status: status, refreshStatus: "not_requested",
            observations: status == "unavailable" ? nil : observation, share: share,
            partial: partial)
        ])
    }
    checkTrue(!ResultPresentation.showsEmptyState(ordinary: nil, cache: nil))
    checkTrue(ResultPresentation.showsEmptyState(ordinary: ordinary("missing"), cache: cache()))
    checkTrue(
      !ResultPresentation.showsEmptyState(ordinary: ordinary("empty", tokens: 0), cache: cache()))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("available", events: 1), cache: cache()))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("missing"), cache: cache("enabled", share: 0)))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("missing"), cache: cache("enabled", partial: true)))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("missing"), cache: cache("enabled", accepted: 1)))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("missing"), cache: cache("enabled", rejected: 1)))
    checkTrue(
      !ResultPresentation.showsEmptyState(
        ordinary: ordinary("missing"), cache: cache("unavailable")))
    for status in ["corrupt", "incompatible", "unavailable"] {
      checkTrue(!ResultPresentation.showsEmptyState(ordinary: ordinary(status), cache: cache()))
    }
  }

  func testMenuRoutesSelectDestinationAndClearClient() {
    let navigation = AppNavigation()
    navigation.select(.integrations, client: "codex")
    checkEqual(navigation.section, .integrations)
    checkEqual(navigation.client, "codex")
    let first = navigation.requestID
    navigation.select(.integrations, client: "codex")
    checkTrue(first != navigation.requestID)
    checkEqual(navigation.client, "codex")
    navigation.select(.pack)
    checkEqual(navigation.section, .pack)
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
    checkEqual(
      ClientGroup.group([item("claude", "output_hook", .configured)])[0].summary, "Configured")
    let mixed = ClientGroup.group([
      item("claude", "output_hook", .configured), item("claude", "scoped_mcp", .notConfigured),
    ])
    checkEqual(mixed[0].summary, "1 of 2 configured")
    checkTrue(ClientGroup.group([]).isEmpty)
  }
}
