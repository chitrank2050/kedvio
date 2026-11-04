import SwiftUI

struct OnboardingView: View {
  @ObservedObject var model: AppModel
  var embedded = false
  @StateObject private var details = DisclosureState()
  var body: some View {
    if embedded { content.padding(16) } else { KedvioPanel { content } }
  }
  private var content: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack(spacing: 12) {
        Image(systemName: "cpu").font(.system(size: 16)).foregroundStyle(KedvioStyle.accent)
          .frame(width: 32, height: 32).background(
            KedvioStyle.soft, in: RoundedRectangle(cornerRadius: 10)
          )
          .accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 3) {
          Text(model.inspection.value == nil ? "Set up your core" : "Kedvio core").font(
            .system(size: 13, weight: .semibold))
          Text(
            model.inspection.value.map { "Version \($0.coreVersion) · independent CLI" }
              ?? "One core for the app and terminal"
          )
          .font(.system(size: 12)).foregroundStyle(KedvioStyle.secondary)
        }.frame(maxWidth: .infinity, alignment: .leading)
        if model.inspection.value != nil {
          StatusPill(
            title: model.inspection.isStale ? "Stale" : "Available",
            tone: model.inspection.isStale ? .warning : .verified)
        }
        Button {
          details.expanded.toggle()
        } label: {
          Image(systemName: details.expanded ? "chevron.up" : "ellipsis")
            .font(.system(size: 13, weight: .medium)).frame(width: 26, height: 26)
        }.buttonStyle(.borderless).accessibilityLabel(
          details.expanded ? "Hide core details" : "Show core details")
      }
      if model.inspection.value == nil {
        if model.packagedEngine != nil {
          Text(
            "Install the bundled core outside this app. Existing terminal commands and measurement choices stay intact."
          )
          .font(.callout).foregroundStyle(KedvioStyle.secondary)
          Button("Review installation…") { model.reviewEngineInstallation() }.buttonStyle(
            KedvioPrimaryButtonStyle())
        } else {
          InlineNotice(message: "Choose a trusted CLI in Advanced connection.")
        }
      }
      if details.expanded {
        Divider()
        VStack(alignment: .leading, spacing: 8) {
          Text("Executable").font(.caption.weight(.medium))
          SelectablePath(path: model.executable)
          Text("State directory").font(.caption.weight(.medium))
          SelectablePath(path: model.root)
          if let engine = model.packagedEngine {
            Text(
              "Bundled version \(engine.version). The installed core and integrations remain usable after app removal."
            )
            .font(.caption).foregroundStyle(KedvioStyle.secondary)
            if model.inspection.value != nil {
              Button("Review bundled installation…") { model.reviewEngineInstallation() }
            }
          }
        }
      }
    }.disabled(model.busy)
  }
}
