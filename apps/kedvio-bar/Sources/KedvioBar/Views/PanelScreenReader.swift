import AppKit
import SwiftUI

/// App-owned screen measurements use observation compatible with Command Line Tools builds.
final class PanelScreenState: ObservableObject {
  @Published var size = NSScreen.main?.visibleFrame.size ?? CGSize(width: 792, height: 664)
}

/// Screen bounds belong to the menu's host window, not the current pointer location.
struct PanelScreenReader: NSViewRepresentable {
  let changed: (CGSize) -> Void
  func makeNSView(context: Context) -> ScreenView { ScreenView(changed: changed) }
  func updateNSView(_ view: ScreenView, context: Context) { view.changed = changed }

  final class ScreenView: NSView {
    var changed: (CGSize) -> Void
    private var lastSize: CGSize?
    init(changed: @escaping (CGSize) -> Void) {
      self.changed = changed
      super.init(frame: .zero)
    }
    required init?(coder: NSCoder) { nil }
    override func viewDidMoveToWindow() {
      super.viewDidMoveToWindow()
      NotificationCenter.default.removeObserver(self)
      if let window {
        NotificationCenter.default.addObserver(
          self, selector: #selector(readScreen), name: NSWindow.didChangeScreenNotification,
          object: window)
        NotificationCenter.default.addObserver(
          self, selector: #selector(readScreen),
          name: NSApplication.didChangeScreenParametersNotification,
          object: nil)
      }
      readScreen()
    }
    @objc private func readScreen() {
      guard let size = window?.screen?.visibleFrame.size, size != lastSize else { return }
      lastSize = size
      DispatchQueue.main.async { [weak self] in self?.changed(size) }
    }
    deinit { NotificationCenter.default.removeObserver(self) }
  }
}
