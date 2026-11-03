import SwiftUI

struct OnboardingView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    GroupBox("Connect your engine") {
      VStack(alignment: .leading, spacing: 10) {
        if let engine = model.packagedEngine {
          Text("Packaged Kedvio \(engine.version)").font(.headline)
          Text(
            "Install the matching CLI outside this app. Existing terminal installations are preserved. No workspace or usage collection is needed."
          )
          Text("Destination: \(model.root)/bin/kedvio").font(.caption).textSelection(.enabled)
          Button("Review engine installation…") { model.reviewEngineInstallation() }.disabled(
            model.busy)
        } else {
          Text(
            "This development bundle has no compatible packaged engine. Select a trusted installed CLI below."
          )
        }
        if model.managementBusy { ProgressView("Core operation in progress…") }
        if let status = model.managementStatus { Text(status).font(.callout) }
        Text(
          "You can also select an existing CLI below. The app is optional; terminal onboarding works independently."
        )
        .font(.caption).foregroundStyle(.secondary)
      }.frame(maxWidth: .infinity, alignment: .leading).padding(8)
    }
  }
}
