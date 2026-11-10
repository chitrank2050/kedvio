import SwiftUI

/// Four labeled destinations remain visible, including on constrained displays.
struct PanelNavigationView: View {
  let destination: AppDestination
  var usesGrid = false
  var reviewActive = false
  let navigate: (AppDestination) -> Void
  var body: some View {
    Group {
      if usesGrid {
        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 4) {
          destinations
        }
      } else {
        HStack(spacing: 4) { destinations }
      }
    }.padding(.horizontal, 16).padding(.bottom, 12)
      .accessibilityElement(children: .contain).accessibilityLabel("Navigation")
  }
  private var destinations: some View {
    ForEach(AppDestination.allCases) { item in
      Button {
        navigate(item)
      } label: {
        HStack(spacing: 8) {
          Image(systemName: item.symbol).font(KedvioTypography.rowIcon).frame(width: 20)
          Text(item.rawValue).font(
            .system(size: 12, weight: destination == item ? .semibold : .medium))
        }
        .foregroundStyle(destination == item ? KedvioStyle.ink : KedvioStyle.secondary)
        .frame(maxWidth: .infinity).frame(height: 36)
        .background(
          destination == item ? KedvioStyle.selected : .clear,
          in: RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius)
        )
        .contentShape(RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius))
      }.buttonStyle(KedvioRowButtonStyle()).disabled(reviewActive)
        .accessibilityAddTraits(destination == item ? .isSelected : [])
        .help(reviewActive ? "Finish or cancel the current review first" : item.rawValue)
    }
  }
}
