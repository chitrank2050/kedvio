import SwiftUI

struct PlanReviewView: View {
  @ObservedObject var model: AppModel
  let preview: ManagementPreview
  private var clientTitle: String {
    guard let client = preview.request.client else { return "Local core" }
    return [
      "claude": "Claude Code", "codex": "Codex", "opencode": "OpenCode", "vscode": "VS Code",
      "antigravity": "Antigravity",
    ][client] ?? client
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack(spacing: 14) {
        Image(systemName: "checklist").font(.title).foregroundStyle(.tint)
          .padding(12).background(
            Color.accentColor.opacity(0.09), in: RoundedRectangle(cornerRadius: 14)
          ).accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 5) {
          Text("Review changes").font(.title2.weight(.semibold))
          Text("\(preview.request.action.title) · \(clientTitle)").font(.callout).foregroundStyle(
            .secondary)
        }
        Spacer()
        if preview.effects.contains(where: \.network) {
          StatusPill(title: "Network access", tone: .warning)
        }
      }.padding(24)
      Divider()
      ScrollView {
        VStack(alignment: .leading, spacing: 20) {
          VStack(alignment: .leading, spacing: 8) {
            Text("Selected connection").font(.headline)
            Text("Engine").font(.caption.weight(.medium)).foregroundStyle(.secondary)
            Text(preview.executable).font(.caption.monospaced()).textSelection(.enabled)
            Text("State directory").font(.caption.weight(.medium)).foregroundStyle(.secondary)
            Text(preview.root).font(.caption.monospaced()).textSelection(.enabled)
          }
          Text("\(preview.effects.count) items to review").font(.headline)
          ForEach(Array(preview.effects.enumerated()), id: \.offset) { _, effect in
            KedvioPanel {
              VStack(alignment: .leading, spacing: 9) {
                if effect.network {
                  Label("Network action", systemImage: "network").font(.caption.weight(.semibold))
                }
                Text(effect.change).font(.callout)
                Text(effect.path).font(.caption.monospaced()).foregroundStyle(.secondary)
                  .fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
              }
            }
          }
        }.padding(24).frame(maxWidth: .infinity, alignment: .leading)
      }.background(Color(nsColor: .windowBackgroundColor))
      Divider()
      VStack(alignment: .leading, spacing: 16) {
        InlineNotice(
          message:
            "The core rechecks this review before applying. User edits invalidate it. Measurement consent stays unchanged.",
          symbol: "lock.shield")
        HStack {
          Button("Cancel") { model.managementPreview = nil }.keyboardShortcut(.cancelAction)
          Spacer()
          Button("Apply reviewed changes") { model.applyReviewedIntegration() }
            .buttonStyle(.borderedProminent).keyboardShortcut(.defaultAction)
        }.controlSize(.large)
      }.padding(24)
    }.frame(width: 660, height: 640)
  }
}
