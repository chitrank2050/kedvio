import Foundation

/// The menu fits the current display without giving up persistent primary navigation.
struct MenuPanelLayout {
  let size: CGSize
  var usesRail: Bool { size.width >= 560 && size.height >= 560 }

  init(available: CGSize) {
    size = CGSize(
      width: min(760, max(1, available.width - 32)),
      height: min(600, max(1, available.height - 64)))
  }
}
