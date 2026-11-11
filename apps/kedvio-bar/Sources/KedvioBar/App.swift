import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  static weak var current: AppDelegate?
  private let navigation = AppNavigation.shared
  private let taskWindows = TaskWindows()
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
    if initial != .overview { AppModel.shared.showingWelcome = false }
    applyAppearance()
    AppModel.shared.refresh()
    if initial.requiresWindow { showPack() }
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

  func open(_ section: AppSection, client: String? = nil) {
    if section.requiresWindow {
      showPack()
    } else if navigation.request(
      section, client: client, reviewActive: AppModel.shared.managementPreview != nil)
    {
      AppModel.shared.showingWelcome = false
    }
  }

  func showContext(_ task: AppTask) {
    let window = taskWindows.window(for: task) {
      let coordinator = AppModel.shared.contextTask(task)
      let window = NSWindow(
        contentViewController: NSHostingController(
          rootView: ContextTaskView(model: AppModel.shared, task: coordinator)))
      window.title = "Context — Kedvio"
      window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
      window.setContentSize(NSSize(width: 900, height: 640))
      window.contentMinSize = NSSize(width: 720, height: 540)
      window.center()
      return window
    }
    applyAppearance()
    window.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
  }

  private func showPack() {
    let window = taskWindows.window(for: .pack) {
      let window = NSWindow(
        contentViewController: NSHostingController(rootView: MainView(model: AppModel.shared)))
      window.title = "Pack context — Kedvio"
      window.styleMask = [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView]
      window.titlebarAppearsTransparent = true
      window.isOpaque = false
      window.backgroundColor = .windowBackgroundColor
      window.toolbarStyle = .unifiedCompact
      let chromeHeight = window.frame.height - window.contentLayoutRect.height
      window.setContentSize(NSSize(width: 900, height: 640 + chromeHeight))
      window.contentMinSize = NSSize(width: 720, height: 540 + chromeHeight)
      window.center()
      return window
    }
    applyAppearance()
    window.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
  }

  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    // Reopening the app never creates an Overview window. Its status item remains available.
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
  @StateObject private var navigation = AppNavigation.shared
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
      MenuRootView(
        model: model, navigation: navigation,
        openPack: { AppDelegate.current?.open(.pack) },
        openContextTask: { AppDelegate.current?.showContext($0) })
    }.menuBarExtraStyle(.window)
  }
}
