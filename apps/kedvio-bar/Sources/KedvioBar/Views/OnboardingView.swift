import SwiftUI

struct OnboardingView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    KedvioPanel {
      VStack(alignment: .leading, spacing: 18) {
        HStack(spacing: 12) {
          Image(systemName: "cpu").font(.title2).foregroundStyle(.tint).accessibilityHidden(true)
          VStack(alignment: .leading, spacing: 4) {
            Text(model.inspection.value == nil ? "Set up Kedvio" : "Your Kedvio core").font(
              .headline)
            Text("One core for the app and the command line.").font(.callout).foregroundStyle(
              .secondary)
          }
          Spacer()
          if let core = model.inspection.value {
            StatusPill(
              title: model.inspection.isStale
                ? "Stale inspection" : "Connected · \(core.coreVersion)",
              tone: model.inspection.isStale ? .warning : .verified)
          }
        }
        if let engine = model.packagedEngine {
          if model.inspection.value == nil {
            Text(
              "Install the bundled core outside this app. Your existing terminal commands are preserved; no workspace or usage collection is needed."
            ).font(.callout).foregroundStyle(.secondary)
            Button("Review installation…") { model.reviewEngineInstallation() }
              .buttonStyle(.borderedProminent).controlSize(.large)
          }
          DisclosureGroup("Bundled installation details") {
            VStack(alignment: .leading, spacing: 10) {
              Text("Bundled version \(engine.version)").font(.callout)
              SelectablePath(path: "\(model.root)/bin/kedvio")
              Text(
                "This durable core and its configured integrations remain usable after app removal."
              )
              .font(.caption).foregroundStyle(.secondary)
              if model.inspection.value != nil {
                Button("Review bundled installation…") { model.reviewEngineInstallation() }
              }
            }.padding(.top, 8)
          }.font(.callout)
        } else {
          InlineNotice(
            message:
              "This bundle has no compatible packaged engine. Select a trusted existing CLI in Advanced connection below."
          )
        }
      }
    }.disabled(model.busy)
  }
}
