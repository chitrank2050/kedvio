import AppKit

/// Retaining one window per task keeps drafts alive through close and reopen.
@MainActor
final class TaskWindows {
  private var windows: [AppTask: NSWindow] = [:]
  func window(for task: AppTask, make: () -> NSWindow) -> NSWindow {
    if let existing = windows[task] { return existing }
    let window = make()
    window.isReleasedWhenClosed = false
    windows[task] = window
    return window
  }
}
