import SwiftUI

/// Shared geometry keeps the panel, setup, reviews and pack editor on the same rhythm.
enum KedvioSpacing {
  static let tight: CGFloat = 4
  static let small: CGFloat = 8
  static let medium: CGFloat = 12
  static let content: CGFloat = 16
  static let page: CGFloat = 20
  static let section: CGFloat = 24
}

enum KedvioGeometry {
  static let controlHeight: CGFloat = 32
  static let controlRadius: CGFloat = 8
  static let surfaceRadius: CGFloat = 12
  static let rowIconSize: CGFloat = 32
  static let rowTextInset: CGFloat = KedvioSpacing.content + rowIconSize + KedvioSpacing.medium
}

/// Text and symbol roles are shared; metrics and navigation retain their distinct hierarchy.
enum KedvioTypography {
  static let title = Font.system(size: 24, weight: .semibold)
  static let toolbar = Font.system(size: 14, weight: .semibold)
  static let section = Font.system(size: 13, weight: .semibold)
  static let body = Font.system(size: 13)
  static let bodyEmphasis = Font.system(size: 13, weight: .medium)
  static let caption = Font.system(size: 12)
  static let detail = Font.system(size: 11)
  static let metric = Font.system(size: 32, weight: .semibold)
  static let controlIcon = Font.system(size: 14, weight: .medium)
  static let rowIcon = Font.system(size: 16, weight: .medium)
  static let navigationIcon = Font.system(size: 18, weight: .medium)
}

/// Decorative symbols share a tile size and optical weight across all content rows.
struct KedvioIcon: View {
  let symbol: String
  var prominent = false
  var tint: Color = KedvioStyle.secondary
  var body: some View {
    Image(systemName: symbol)
      .font(prominent ? .system(size: 22, weight: .medium) : KedvioTypography.rowIcon)
      .foregroundStyle(tint)
      .frame(
        width: prominent ? 44 : KedvioGeometry.rowIconSize,
        height: prominent ? 44 : KedvioGeometry.rowIconSize
      )
      .background(
        prominent ? KedvioStyle.soft : KedvioStyle.canvas,
        in: RoundedRectangle(
          cornerRadius: prominent ? KedvioGeometry.surfaceRadius : KedvioGeometry.controlRadius)
      )
      .accessibilityHidden(true)
  }
}
