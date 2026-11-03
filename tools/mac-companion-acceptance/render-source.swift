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
      try draw(
        MainView(model: model, navigation: AppNavigation()).environment(\.colorScheme, scheme),
        size: NSSize(width: 1040, height: 700),
        to: base.appendingPathComponent("overview-\(name)-sample.png"))
      try draw(
        MenuSummaryView(model: model, openSection: { _, _ in }).environment(\.colorScheme, scheme),
        size: NSSize(width: 360, height: 600),
        to: base.appendingPathComponent("menu-\(name)-sample.png"))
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
