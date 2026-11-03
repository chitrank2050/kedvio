import SwiftUI

struct OnboardingView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    KedvioPanel {
      VStack(alignment: .leading, spacing: 12) {
        HStack(spacing: 12) {
          Image(systemName: "cpu").font(.title2).foregroundStyle(.tint).accessibilityHidden(true)
          VStack(alignment: .leading, spacing: 4) {
            Text(model.inspection.value == nil ? "Set up Kedvio" : "CLI engine").font(
              .headline)
            Text(
              model.inspection.value.map { "Kedvio \($0.coreVersion) · independent of this app" }
                ?? "One core for the app and the command line."
            ).font(.callout).foregroundStyle(KedvioStyle.secondary)
          }
          Spacer()
          if let core = model.inspection.value {
            StatusPill(
              title: model.inspection.isStale
                ? "Stale inspection" : "Connected · \(core.coreVersion)",
              tone: model.inspection.isStale ? .warning : .verified)
          }
        }
        if model.inspection.value == nil {
          if model.packagedEngine != nil {
            Text(
              "Install the bundled core outside this app. Existing terminal commands stay intact; no workspace or measurement is needed."
            )
            .font(.callout).foregroundStyle(KedvioStyle.secondary)
            Button("Review installation…") { model.reviewEngineInstallation() }
              .buttonStyle(KedvioPrimaryButtonStyle())
          } else {
            InlineNotice(message: "Select a trusted existing CLI in Advanced connection below.")
          }
        }
        DisclosureGroup("Details") {
          VStack(alignment: .leading, spacing: 8) {
            Text("Selected executable").font(.caption.weight(.medium))
            SelectablePath(path: model.executable)
            Text("State directory").font(.caption.weight(.medium))
            SelectablePath(path: model.root)
            if let engine = model.packagedEngine {
              Text("Bundled version \(engine.version)").font(.caption)
              Text(
                "The durable core and its configured integrations remain usable after app removal."
              )
              .font(.caption).foregroundStyle(KedvioStyle.secondary)
              if model.inspection.value != nil {
                Button("Review bundled installation…") { model.reviewEngineInstallation() }
              }
            }
          }.padding(.top, 8)
        }.font(.callout)
      }
    }.disabled(model.busy)
  }
}
