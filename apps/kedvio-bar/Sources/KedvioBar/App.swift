import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  static weak var current: AppDelegate?
  private let navigation = AppNavigation()
  private var entryWindow: NSWindow?
  private var observers: [NSObjectProtocol] = []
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
      ? .workspace : arguments.contains("--settings") ? .settings : .dashboard
    navigation.select(initial)
    if initial != .dashboard { AppModel.shared.finishWelcome() }
    let window = NSWindow(
      contentViewController: NSHostingController(
        rootView: MainView(model: AppModel.shared, navigation: navigation)))
    window.title = "Kedvio"
    window.styleMask = [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView]
    window.titlebarAppearsTransparent = true
    window.isOpaque = false
    window.backgroundColor = .clear
    window.toolbarStyle = .unifiedCompact
    window.setContentSize(NSSize(width: 1040, height: 700))
    window.isReleasedWhenClosed = false
    window.center()
    window.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
    entryWindow = window
  }
  func showMain(section: AppSection? = nil, client: String? = nil) {
    if let section {
      AppModel.shared.finishWelcome()
      navigation.select(section, client: client)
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
    MenuBarExtra("Kedvio", systemImage: "shippingbox") {
      MenuSummaryView(model: model) { section, client in
        AppDelegate.current?.showMain(section: section, client: client)
      }
    }.menuBarExtraStyle(.window)
    Window("Workspace context", id: "workspace") { WorkspaceView(model: model) }
    Window("Kedvio settings", id: "settings") { SettingsView(model: model) }.windowResizability(
      .contentSize)
    Window("Kedvio diagnostics", id: "diagnostics") {
      ScrollView {
        VStack(alignment: .leading, spacing: 12) {
          Text("Manual diagnostics").font(.title2)
          if model.diagnosticBusy { ProgressView("Checking selected installation…") }
          Text(model.diagnostics ?? "Choose Diagnostics to check the selected installation.")
            .textSelection(.enabled)
        }.padding(24).frame(maxWidth: .infinity, alignment: .leading)
      }.frame(width: 550, height: 420)
    }
  }
}
