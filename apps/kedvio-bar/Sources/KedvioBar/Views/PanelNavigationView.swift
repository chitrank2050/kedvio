import SwiftUI

/// Persistent destinations remain separate from the scrolling task and its reviewed actions.
struct PanelNavigationView: View {
  let section: AppSection
  var compact = false
  var reviewActive = false
  var packUnavailable = false
  let navigate: (AppSection, String?) -> Void
  private let primary: [AppSection] = [.overview, .integrations, .measurements]

  var body: some View {
    Group {
      if compact {
        HStack(spacing: 4) {
          ForEach(primary + [.diagnostics, .settings]) { destination in
            item(destination)
          }
          tools
        }.padding(8)
      } else {
        VStack(spacing: 8) {
          KedvioBrand(compact: true, markOnly: true).padding(.top, 12).padding(.bottom, 8)
            .accessibilityLabel("Kedvio")
          ForEach(primary) { destination in item(destination) }
          Spacer(minLength: 12)
          item(.pack)
          item(.diagnostics)
          item(.settings)
          tools.padding(.bottom, 10)
        }.padding(.horizontal, 8).frame(width: 82)
      }
    }
    .background(KedvioStyle.sidebar.opacity(0.42))
    .accessibilityElement(children: .contain)
    .accessibilityLabel("Navigation")
  }

  private func item(_ destination: AppSection) -> some View {
    Button {
      navigate(destination, nil)
    } label: {
      VStack(spacing: 5) {
        Image(systemName: destination.symbol).font(.system(size: 18, weight: .medium))
          .frame(height: 22)
        Text(destination == .pack ? "Pack" : destination.rawValue)
          .font(.system(size: 10, weight: section == destination ? .semibold : .medium))
          .lineLimit(1).minimumScaleFactor(0.85)
      }
      .foregroundStyle(section == destination ? KedvioStyle.ink : KedvioStyle.secondary)
      .frame(maxWidth: .infinity).frame(height: compact ? 44 : 48)
      .background {
        if section == destination {
          RoundedRectangle(cornerRadius: 12).fill(KedvioStyle.selected)
            .overlay(
              RoundedRectangle(cornerRadius: 12).strokeBorder(
                KedvioStyle.quietSeparator.opacity(0.5)))
        }
      }.contentShape(RoundedRectangle(cornerRadius: 12))
    }
    .buttonStyle(.plain)
    .disabled(reviewActive || (destination == .pack && packUnavailable))
    .accessibilityLabel(
      destination == .pack ? "Pack context in a separate window" : destination.rawValue
    )
    .accessibilityAddTraits(section == destination ? .isSelected : [])
    .help(reviewActive ? "Finish or cancel the current review first" : destination.rawValue)
  }

  private var tools: some View {
    Menu {
      if compact {
        Button("Pack context…") { navigate(.pack, nil) }.disabled(packUnavailable || reviewActive)
      }
      Button("Quit Kedvio") { NSApp.terminate(nil) }.keyboardShortcut("q")
    } label: {
      Image(systemName: "ellipsis").font(.system(size: 16, weight: .medium))
        .frame(width: 32, height: 28)
    }.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("More actions")
  }
}
