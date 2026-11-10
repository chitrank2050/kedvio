import Foundation

/// Fit the actual host screen, retaining sixteen points of clearance on each edge.
enum PanelGeometry {
  static func resolve(visibleWidth: CGFloat, visibleHeight: CGFloat) -> CGSize {
    CGSize(width: min(620, max(1, visibleWidth - 32)), height: min(640, max(1, visibleHeight - 32)))
  }
  static func navigationUsesGrid(availableWidth: CGFloat) -> Bool { availableWidth < 520 }
}

struct MenuPanelLayout {
  let size: CGSize
  var usesGrid: Bool { PanelGeometry.navigationUsesGrid(availableWidth: size.width) }
  init(available: CGSize) {
    size = PanelGeometry.resolve(visibleWidth: available.width, visibleHeight: available.height)
  }
}
