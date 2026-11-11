import SwiftUI

/// Explicit workspace tasks do not gate global connection or integration controls.
struct ContextView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  let openPack: () -> Void
  var openTask: (AppTask) -> Void = { _ in }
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
        ForEach([AppTask.outline, .map, .expand, .learn], id: \.self) { task in
          Button {
            openTask(task)
          } label: {
            HStack(spacing: KedvioSpacing.medium) {
              KedvioIcon(
                symbol: task == .outline
                  ? "list.bullet.indent"
                  : task == .map
                    ? "point.3.connected.trianglepath.dotted"
                    : task == .expand ? "archivebox" : "text.book.closed")
              VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
                Text(
                  task == .outline
                    ? "Outline a file"
                    : task == .map
                      ? "Map a workspace"
                      : task == .expand ? "Retrieve an artifact" : "Suggest guidelines"
                ).font(KedvioTypography.bodyEmphasis)
                Text(
                  task == .outline
                    ? "Inspect declarations without full source"
                    : task == .map
                      ? "Find structural file dependencies"
                      : task == .expand
                        ? "Preview saved output by its explicit ID"
                        : "Review suggestions before changing instructions"
                )
                .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
              }
              Spacer()
              Image(systemName: "arrow.up.right").font(KedvioTypography.controlIcon)
            }.padding(KedvioSpacing.content).background(
              KedvioStyle.soft, in: RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius))
          }.buttonStyle(KedvioRowButtonStyle()).disabled(
            !model.configured || model.busy || !model.supportsContext(task)
          )
          .help(
            model.supportsContext(task)
              ? "Open context task"
              : "This CLI does not advertise this task. Choose a compatible CLI in Settings.")
        }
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
