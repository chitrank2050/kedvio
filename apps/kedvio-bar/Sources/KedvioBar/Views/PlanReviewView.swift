import SwiftUI

struct PlanReviewView: View {
  @ObservedObject var model: AppModel
  let preview: ManagementPreview
  var compact = false
  @FocusState private var cancelFocused: Bool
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
            KedvioStyle.soft, in: RoundedRectangle(cornerRadius: 14)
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
      }.padding(20)
      Divider()
      ScrollView {
        VStack(alignment: .leading, spacing: 20) {
          VStack(alignment: .leading, spacing: 8) {
            Text("Selected connection").font(.headline)
            Text("Engine").font(.caption.weight(.medium)).foregroundStyle(KedvioStyle.secondary)
            Text(preview.executable).font(.caption.monospaced()).textSelection(.enabled)
            Text("State directory").font(.caption.weight(.medium)).foregroundStyle(
              KedvioStyle.secondary)
            Text(preview.root).font(.caption.monospaced()).textSelection(.enabled)
          }
          Text(
            "\(preview.effects.count) \(preview.effects.count == 1 ? "item" : "items") to review"
          ).font(.headline)
          ForEach(Array(preview.effects.enumerated()), id: \.offset) { _, effect in
            KedvioPanel {
              VStack(alignment: .leading, spacing: 9) {
                if effect.network {
                  Label("Network action", systemImage: "network").font(.caption.weight(.semibold))
                }
                Text(effect.change).font(.callout)
                Text(effect.path).font(.caption.monospaced()).foregroundStyle(KedvioStyle.secondary)
                  .fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
              }
            }
          }
        }.padding(20).frame(maxWidth: .infinity, alignment: .leading)
      }.background(KedvioStyle.surface)
      Divider()
      TimelineView(.periodic(from: .now, by: 1)) { context in
        let expired = context.date.timeIntervalSince1970 >= Double(preview.expiresAt)
        VStack(alignment: .leading, spacing: 16) {
          InlineNotice(
            message:
              "The core rechecks this review before applying. User edits invalidate it. Measurement consent stays unchanged.",
            symbol: "lock.shield")
          if expired {
            InlineNotice(
              message: "This review expired. Generate a new review before making changes.",
              symbol: "clock.badge.exclamationmark")
          }
          HStack {
            Button("Cancel") { model.managementPreview = nil }.keyboardShortcut(.cancelAction)
              .focused($cancelFocused)
            Spacer()
            if expired {
              Button("Regenerate review") { model.regenerateReview(preview) }
                .buttonStyle(KedvioPrimaryButtonStyle())
            } else {
              Button("Apply reviewed changes") { model.applyReviewedIntegration() }
                .buttonStyle(KedvioPrimaryButtonStyle())
            }
          }.controlSize(.regular)
        }.padding(20)
      }
    }.frame(
      minWidth: compact ? 0 : 480, idealWidth: compact ? nil : 580,
      maxWidth: compact ? .infinity : 620, minHeight: compact ? 240 : 360,
      idealHeight: compact ? 600 : 540, maxHeight: compact ? .infinity : 620
    )
    .defaultFocus($cancelFocused, true)
    .background(KedvioStyle.surface).foregroundStyle(KedvioStyle.ink).tint(KedvioStyle.accent)
  }
}
