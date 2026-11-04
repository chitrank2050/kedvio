// Source-based component previews use invented data and never run a CLI or inspect another app.
import AppKit
import SwiftUI

@main struct RenderSource {
  @MainActor static func main() async throws {
    _ = NSApplication.shared
    guard CommandLine.arguments.count == 2 else { throw CocoaError(.fileReadInvalidFileName) }
    let base = URL(fileURLWithPath: CommandLine.arguments[1])
    try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
    let suite = "com.kedvio.companion.test.preview"
    guard let defaults = UserDefaults(suiteName: suite) else { return }
    defer { defaults.removePersistentDomain(forName: suite) }
    let preferences = Preferences(defaults: defaults)
    preferences.welcomeCompleted = true
    preferences.executable = "/synthetic/kedvio"
    preferences.root = "/synthetic/state"
    let model = AppModel(
      preferences: preferences, stagingBase: base.appendingPathComponent("staging"),
      packagedEngine: nil)
    let integrations = ["claude", "codex", "opencode"].map {
      CoreIntegration(
        client: $0, mechanism: "managed_guidance",
        status: $0 == "opencode" ? .drifted : .configured,
        enabled: true, reason: "Illustrative fixture", activity: nil, supportedActions: [],
        reconfigurable: false)
    }
    model.inspection.update(
      .success(
        CoreInspection(
          schema: 1, coreVersion: "0.3.2", executable: "/synthetic/kedvio",
          root: "/synthetic/state", managementSchema: 1, managementActions: [], operations: nil,
          cacheSchema: 1, integrations: integrations,
          consent: CoreConsent(ordinary: .enabled, claude: .enabled, codex: .enabled))))
    model.ordinary.update(
      .success(
        OrdinaryReport(
          ledgerStatus: "available", eventCount: 42, estimatedTokens: 128400, estimatedUSD: nil,
          costPerMillion: nil, measuredInput: 203000, measuredOutput: 74600)))
    model.cache.update(
      .success(
        CacheReport(
          schema: 1, metric: "covered_cache_read_input_token_share",
          clients: [
            CacheClient(
              client: "claude", status: "enabled", refreshStatus: "not_requested",
              observations: nil, share: 72, partial: false),
            CacheClient(
              client: "codex", status: "enabled", refreshStatus: "not_requested", observations: nil,
              share: 61, partial: false),
          ])))
    for (name, scheme, appearance) in [
      ("light", ColorScheme.light, NSAppearance.Name.aqua), ("dark", .dark, .darkAqua),
    ] {
      NSApp.appearance = NSAppearance(named: appearance)
      model.replayWelcome()
      try draw(
        MainView(model: model, navigation: AppNavigation()).environment(\.colorScheme, scheme),
        size: NSSize(width: 1040, height: 700),
        to: base.appendingPathComponent("welcome-\(name).png"))
      model.finishWelcome()

      try draw(
        MainView(model: model, navigation: AppNavigation()).environment(\.colorScheme, scheme),
        size: NSSize(width: 1040, height: 700),
        to: base.appendingPathComponent("overview-\(name)-sample.png"))
      for section in [AppSection.integrations, .workspace, .settings, .diagnostics] {
        try draw(
          MainView(model: model, navigation: AppNavigation(section: section)).environment(
            \.colorScheme, scheme),
          size: NSSize(width: 1040, height: 700),
          to: base.appendingPathComponent("\(section.rawValue.lowercased())-\(name)-sample.png"))
      }
      try draw(
        MainView(model: model, navigation: AppNavigation(section: .workspace)).environment(
          \.colorScheme, scheme),
        size: NSSize(width: 820, height: 600),
        to: base.appendingPathComponent("workspace-\(name)-minimum.png"))
      let review = ManagementPreview(
        schema: 1, id: "synthetic-review", expiresAt: 0,
        root: "/synthetic/state", executable: "/synthetic/kedvio",
        request: ReviewedRequest(
          action: .connectMcp, client: "codex", clientExecutable: nil, seed: nil,
          expectedSha256: nil, destination: nil, workspaceRoots: ["/synthetic/workspace"],
          artifactIds: []),
        effects: [
          ManagementEffect(
            path: "/synthetic/home/.codex/config.toml",
            change: "Register read-only workspace tools for the selected workspace.", network: false
          )
        ])
      try draw(
        PlanReviewView(model: model, preview: review).environment(\.colorScheme, scheme),
        size: NSSize(width: 620, height: 620),
        to: base.appendingPathComponent("review-\(name)-sample.png"))
      try draw(
        MenuSummaryView(model: model, openSection: { _, _ in }).environment(\.colorScheme, scheme),
        size: NSSize(width: 360, height: 500),
        to: base.appendingPathComponent("menu-\(name)-sample.png"))
    }
    model.ordinary.update(.failure(ReportError.incompatible))
    model.cache.update(.failure(ReportError.incompatible))
    try draw(
      MainView(model: model, navigation: AppNavigation()).environment(\.colorScheme, .dark),
      size: NSSize(width: 1040, height: 700),
      to: base.appendingPathComponent("overview-dark-stale.png"))
    model.inspection.update(
      .success(
        CoreInspection(
          schema: 1, coreVersion: "0.3.2", executable: "/synthetic/kedvio",
          root: "/synthetic/state",
          managementSchema: 1, managementActions: [], operations: nil, cacheSchema: 1,
          integrations: integrations.map {
            CoreIntegration(
              client: $0.client, mechanism: $0.mechanism,
              status: .notConfigured, enabled: false, reason: "Illustrative fresh profile",
              activity: nil,
              supportedActions: [], reconfigurable: false)
          },
          consent: CoreConsent(ordinary: .disabled, claude: .disabled, codex: .disabled))))
    model.ordinary = ReportOutcome<OrdinaryReport>()
    model.ordinary.update(
      .success(
        OrdinaryReport(
          ledgerStatus: "missing", eventCount: 0,
          estimatedTokens: nil, estimatedUSD: nil, costPerMillion: nil, measuredInput: nil,
          measuredOutput: nil)))
    model.cache = ReportOutcome<CacheReport>()
    let emptyObservation = Observations(
      schema: 1, enabled: false,
      counts: Counts(input: nil, read: nil, write: nil, output: nil), accepted: 0,
      coveredInput: 0, coveredRead: 0, refreshedAt: nil,
      coverage: Coverage(
        rejected: 0, unsupported: 0, oversized: 0, partial: 0, uncertain: 0, skipped: 0, backlog: 0)
    )
    model.cache.update(
      .success(
        CacheReport(
          schema: 1, metric: "covered_cache_read_input_token_share",
          clients: ["claude", "codex"].map {
            CacheClient(
              client: $0, status: "not_enabled", refreshStatus: "not_requested",
              observations: emptyObservation, share: nil, partial: false)
          })))
    for (name, scheme, appearance) in [
      ("light", ColorScheme.light, NSAppearance.Name.aqua), ("dark", .dark, .darkAqua),
    ] {
      NSApp.appearance = NSAppearance(named: appearance)
      try draw(
        MainView(model: model, navigation: AppNavigation()).environment(\.colorScheme, scheme),
        size: NSSize(width: 1040, height: 700),
        to: base.appendingPathComponent("overview-\(name)-empty.png"))
      try draw(
        MenuSummaryView(model: model, openSection: { _, _ in }).environment(\.colorScheme, scheme),
        size: NSSize(width: 360, height: 500),
        to: base.appendingPathComponent("menu-\(name)-empty.png"))
    }
    model.inspection = ReportOutcome<CoreInspection>()
    model.ordinary = ReportOutcome<OrdinaryReport>()
    model.cache = ReportOutcome<CacheReport>()
    model.executable = ""
    for (name, scheme, appearance) in [
      ("light", ColorScheme.light, NSAppearance.Name.aqua), ("dark", .dark, .darkAqua),
    ] {
      NSApp.appearance = NSAppearance(named: appearance)
      try draw(
        MenuSummaryView(model: model, openSection: { _, _ in }).environment(\.colorScheme, scheme),
        size: NSSize(width: 360, height: 500),
        to: base.appendingPathComponent("menu-\(name)-disconnected.png"))
    }
    await model.shutdown()
    print(base.path)
  }
  @MainActor static func draw<V: View>(_ view: V, size: NSSize, to url: URL) throws {
    let host = NSHostingView(rootView: view)
    let window = NSWindow(
      contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless], backing: .buffered,
      defer: false)
    window.contentView = host
    host.frame = NSRect(origin: .zero, size: size)
    host.layoutSubtreeIfNeeded()
    guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return }
    host.cacheDisplay(in: host.bounds, to: rep)
    if let data = rep.representation(using: .png, properties: [:]) { try data.write(to: url) }
  }
}
