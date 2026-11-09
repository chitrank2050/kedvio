import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  static weak var current: AppDelegate?
  private let navigation = AppNavigation()
  private var entryWindow: NSWindow?
  private var observers: [NSObjectProtocol] = []
  private var appearanceObserver: NSObjectProtocol?

  func applicationDidFinishLaunching(_ notification: Notification) {
    Self.current = self
    let center = NSWorkspace.shared.notificationCenter
    observers.append(
      center.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main) {
        _ in
        Task { @MainActor in AppModel.shared.sleep() }
      })
    observers.append(
      center.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { _ in
        Task { @MainActor in AppModel.shared.wake() }
      })
    let arguments = CommandLine.arguments
    let initial: AppSection =
      arguments.contains("--workspace")
      ? .pack : arguments.contains("--settings") ? .settings : .overview
    navigation.select(initial)
    if initial != .overview { AppModel.shared.finishWelcome() }
    let window = NSWindow(
      contentViewController: NSHostingController(
        rootView: MainView(model: AppModel.shared, navigation: navigation)))
    window.title = "Kedvio"
    window.styleMask = [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView]
    window.titlebarAppearsTransparent = true
    window.isOpaque = false
    window.backgroundColor = .windowBackgroundColor
    window.toolbarStyle = .unifiedCompact
    let chromeHeight = window.frame.height - window.contentLayoutRect.height
    window.setContentSize(NSSize(width: 1040, height: 700 + chromeHeight))
    window.contentMinSize = NSSize(width: 820, height: 600 + chromeHeight)
    window.isReleasedWhenClosed = false
    window.center()
    applyAppearance()
    window.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
    entryWindow = window
    applyAppearance()
    // Reapply when UserDefaults change (e.g. from SettingsView picker).
    appearanceObserver = NotificationCenter.default.addObserver(
      forName: UserDefaults.didChangeNotification, object: nil, queue: .main
    ) { [weak self] _ in
      Task { @MainActor in
        self?.applyAppearance()
      }
    }
  }

  /// Applies the local appearance to all windows, views and popovers without
  /// touching the system appearance.
  private func applyAppearance() {
    Preferences().appearancePreference.apply()
  }

  func showMain(section: AppSection? = nil, client: String? = nil) {
    if let section {
      if navigation.request(
        section, client: client, reviewActive: AppModel.shared.managementPreview != nil)
      {
        AppModel.shared.finishWelcome()
      }
    }
    entryWindow?.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
  }

  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    showMain()
    return false
  }

  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    Task {
      await AppModel.shared.shutdown()
      sender.reply(toApplicationShouldTerminate: true)
    }
    return .terminateLater
  }
}

@main
struct KedvioBarApp: App {
  @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
  @StateObject private var model: AppModel
  private let instanceLock: InstanceLock
  init() {
    let identity = Bundle.main.bundleIdentifier ?? "com.kedvio.companion.dev"
    do { instanceLock = try InstanceLock.acquire(identity: identity) } catch {
      if case InstanceError.busy = error {
        NSRunningApplication.runningApplications(withBundleIdentifier: identity)
          .first(where: { $0.processIdentifier != ProcessInfo.processInfo.processIdentifier })?
          .activate(options: [])
        exit(0)
      }
      fputs("Kedvio could not verify its single-instance lock.\n", stderr)
      exit(1)
    }
    _model = StateObject(wrappedValue: AppModel.shared)
  }

  var body: some Scene {
    // TODO: replace "k.circle" with the final monochrome template asset once provided.
    MenuBarExtra("Kedvio", systemImage: "k.circle") {
      MenuSummaryView(model: model) { section, client in
        AppDelegate.current?.showMain(section: section, client: client)
      }
    }.menuBarExtraStyle(.window)
  }
}
