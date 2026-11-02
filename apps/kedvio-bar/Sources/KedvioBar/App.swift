import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  private var entryWindow: NSWindow?
  private var observers: [NSObjectProtocol] = []
  func applicationDidFinishLaunching(_ notification: Notification) {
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
    if arguments.contains("--workspace") || arguments.contains("--settings")
      || !AppModel.shared.configured
    {
      let content: AnyView =
        arguments.contains("--workspace")
        ? AnyView(WorkspaceView(model: AppModel.shared))
        : AnyView(SettingsView(model: AppModel.shared))
      let window = NSWindow(contentViewController: NSHostingController(rootView: content))
      window.title = arguments.contains("--workspace") ? "Kedvio workspace" : "Kedvio setup"
      window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
      window.isReleasedWhenClosed = false
      window.center()
      window.makeKeyAndOrderFront(nil)
      NSApp.activate(ignoringOtherApps: true)
      entryWindow = window
    }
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
  @StateObject private var model = AppModel.shared
  var body: some Scene {
    MenuBarExtra("Kedvio", systemImage: "shippingbox") {
      OverviewView(model: model)
    }.menuBarExtraStyle(.window)
    Window("Workspace context", id: "workspace") { WorkspaceView(model: model) }
    Window("Kedvio overview", id: "overview") { OverviewView(model: model) }
      .windowResizability(.contentSize)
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
