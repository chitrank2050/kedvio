import SwiftUI

struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      HStack {
        Label("Kedvio", systemImage: "shippingbox.fill").font(.headline)
        Spacer()
        if model.refreshing { ProgressView().controlSize(.small).accessibilityLabel("Refreshing") }
      }
      StatusPill(
        title: model.inspection.value == nil
          ? "Core not connected"
          : model.inspection.isStale ? "Connection is stale" : "Core connected",
        tone: model.inspection.value == nil
          ? .neutral : model.inspection.isStale ? .warning : .verified)
      if let tokens = model.ordinary.value?.estimatedTokens {
        VStack(alignment: .leading, spacing: 4) {
          Text(tokens.formatted()).font(.system(size: 28, weight: .semibold, design: .rounded))
            .monospacedDigit()
          Text("Estimated tokens reduced").font(.caption).foregroundStyle(.secondary)
          if model.ordinary.isStale {
            Text("Last report is stale").font(.caption).foregroundStyle(.secondary)
          }
        }
      } else {
        Text("Open Kedvio to review setup and recorded results.").font(.callout).foregroundStyle(
          .secondary)
      }
      Button("Open Kedvio") { AppDelegate.current?.showMain() }
        .buttonStyle(.borderedProminent).controlSize(.large).frame(maxWidth: .infinity)
      Divider()
      HStack {
        Button {
          model.refresh()
        } label: {
          Label("Refresh", systemImage: "arrow.clockwise")
        }
        .disabled(!model.configured || model.refreshing)
        Spacer()
        Button("Quit Kedvio") { NSApp.terminate(nil) }
      }.buttonStyle(.borderless).font(.callout)
    }.padding(20).frame(width: 290)
  }
}
