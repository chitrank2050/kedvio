import SwiftUI

struct IntegrationsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 18) {
        Text("Integrations").font(.largeTitle.bold())
        Text(
          "Review each proposed change before the Rust core applies it. Collection consent stays separate."
        )
        .foregroundStyle(.secondary)
        if let core = model.inspection.value {
          if model.inspection.isStale {
            Text("Inspection is stale. Refresh before reviewing changes.").foregroundStyle(.orange)
          }
          ForEach(core.integrations) { integration in
            GroupBox(integration.title) {
              VStack(alignment: .leading, spacing: 8) {
                Text(integration.mechanismLabel).font(.headline)
                Text(integration.status.label)
                Text(integration.reason).font(.callout).foregroundStyle(.secondary)
                Text("Recent execution: no attributed activity evidence available.")
                  .font(.caption).foregroundStyle(.secondary)
                HStack {
                  ForEach(ManagementAction.allCases, id: \.rawValue) { action in
                    if integration.supportedActions.contains(action.rawValue) {
                      Button("Review \(action.title.lowercased())…") {
                        model.reviewIntegration(action, client: integration.client)
                      }.disabled(
                        model.busy || model.inspection.isStale || !core.managementAvailable)
                    }
                  }
                }
              }.frame(maxWidth: .infinity, alignment: .leading).padding(8)
            }
          }
        } else {
          Text("Connect and refresh a compatible engine to inspect client configuration.")
        }
        if model.managementBusy { ProgressView("Core operation in progress…") }
        if let status = model.managementStatus { Text(status).textSelection(.enabled) }
        if model.managementBusy {
          Button("Request cancellation") { Task { await model.cancelManagement() } }
        }
      }.padding(24)
    }
    .sheet(item: $model.managementPreview) { preview in
      VStack(alignment: .leading, spacing: 16) {
        Text("Review integration change").font(.title2.bold())
        Text("\(preview.request.action.title) · \(preview.request.client)").font(.headline)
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
          "The core rechecks this review before applying. User edits invalidate it. Quitting the app leaves configured integrations intact."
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
}
