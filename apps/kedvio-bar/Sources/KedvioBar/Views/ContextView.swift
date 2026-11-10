import SwiftUI

/// Explicit workspace tasks do not gate global connection or integration controls.
struct ContextView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  let openPack: () -> Void
  var body: some View {
    ScrollView {
      PageContent {
        VStack(alignment: .leading, spacing: 8) {
          Text("Context for your next task").font(KedvioTypography.title)
          Text("Select a workspace when you need it. Your CLI and client setup work independently.")
            .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        }.id("introduction")
        Button(action: openPack) {
          HStack(alignment: .top, spacing: 12) {
            KedvioIcon(symbol: "shippingbox")
            VStack(alignment: .leading, spacing: 6) {
              Text("Pack a workspace").font(KedvioTypography.bodyEmphasis)
              Text(
                "Bundle source with a token budget, lexical outlines and targeted secret redaction."
              )
              .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            }
            Spacer()
            Image(systemName: "arrow.up.right").font(KedvioTypography.controlIcon)
          }.padding(16).background(KedvioStyle.soft, in: RoundedRectangle(cornerRadius: 12))
        }.buttonStyle(KedvioRowButtonStyle()).disabled(!model.configured || model.busy).id("pack")
        if !model.configured {
          Text("Connect a CLI in Settings to run workspace tasks.")
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }
      }
    }.scrollPosition(
      id: Binding(
        get: { navigation.scrollAnchors[.context] },
        set: { navigation.scrollAnchors[.context] = $0 }))
  }
}
