import SwiftUI

struct PlanReviewView: View {
  @ObservedObject var model: AppModel
  let preview: ManagementPreview
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      Text("Review proposed changes").font(.title2.bold())
      Text("\(preview.request.action.title) · \(preview.request.client ?? "Local engine")").font(
        .headline)
      Text("Engine: \(preview.executable)\nState: \(preview.root)").font(.caption).textSelection(
        .enabled)
      ScrollView {
        VStack(alignment: .leading, spacing: 12) {
          ForEach(Array(preview.effects.enumerated()), id: \.offset) { _, effect in
            VStack(alignment: .leading, spacing: 3) {
              Text(effect.change)
              Text(effect.path).font(.caption).textSelection(.enabled)
              if effect.network { Text("Requires a network action").foregroundStyle(.orange) }
            }
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
      }
      Text(
        "The core rechecks this review before applying. User edits invalidate it. Measurement consent is unchanged."
      )
      .font(.caption).foregroundStyle(.secondary)
      HStack {
        Button("Cancel") { model.managementPreview = nil }.keyboardShortcut(.cancelAction)
        Spacer()
        Button("Apply reviewed changes") { model.applyReviewedIntegration() }
          .buttonStyle(.borderedProminent).keyboardShortcut(.defaultAction)
      }
    }.padding(24).frame(width: 610, height: 510)
  }
}
