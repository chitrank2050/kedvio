import AppKit
import SwiftUI

/// A focused native editor keeps context access explicit and previews separate from publication.
struct ContextTaskView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var task: ContextTaskCoordinator
  var body: some View {
    VStack(spacing: 0) {
      if let preview = model.managementPreview {
        ScrollView { PlanReviewView(model: model, preview: preview, compact: false) }
      } else {
        ScrollView {
          PageContent(maximumWidth: 880) {
            PageHeading(title: title, subtitle: subtitle)
            KedvioPanel {
              VStack(alignment: .leading, spacing: KedvioSpacing.content) {
                if task.kind == .expand {
                  TextField("Artifact ID (8–64 hexadecimal characters)", text: $task.artifactID)
                    .textFieldStyle(.roundedBorder)
                } else {
                  HStack(alignment: .top) {
                    TextField(
                      task.kind == .outline
                        ? "Absolute source file path" : "Absolute workspace path", text: $task.path
                    )
                    .textFieldStyle(.roundedBorder)
                    Button("Choose…", action: choose)
                  }
                  if task.kind == .map {
                    TextField("Estimated token budget", text: $task.budget).textFieldStyle(
                      .roundedBorder)
                  }
                  if task.kind == .learn {
                    TextField(
                      "Absolute instruction target (.md inside workspace)", text: $task.target
                    ).textFieldStyle(.roundedBorder)
                    TextField("Recent commits (1–200)", text: $task.commitCount).textFieldStyle(
                      .roundedBorder)
                  }
                }
                HStack {
                  Button(task.result == nil ? "Generate preview" : "Generate again") {
                    task.run(connection: model.currentConnection, store: model.store)
                  }.buttonStyle(KedvioPrimaryButtonStyle())
                    .disabled(
                      !model.configured || model.busy || !model.supportsContext(task.kind)
                        || !task.canRun
                    )
                    .keyboardShortcut(.return, modifiers: .command)
                  if task.busy {
                    ProgressView().controlSize(.small)
                    Button("Cancel") { task.invalidate() }
                  }
                }
              }.disabled(task.exporting)
            }
            if let message = task.message { InlineNotice(message: message) }
            ForEach(Array(task.warnings.enumerated()), id: \.offset) { _, warning in
              InlineNotice(message: warning, symbol: "exclamationmark.circle")
            }
            if let learned = task.learned {
              KedvioPanel {
                Text("Choose guidelines to review").font(KedvioTypography.section)
                ForEach(learned.rules) { rule in
                  Toggle(
                    isOn: Binding(
                      get: { task.selectedRules.contains(rule.id) },
                      set: { selected in
                        if selected {
                          task.selectedRules.insert(rule.id)
                        } else {
                          task.selectedRules.remove(rule.id)
                        }
                      })
                  ) {
                    VStack(alignment: .leading, spacing: 6) {
                      Text(rule.ruleText).textSelection(.enabled)
                      Text(rule.reason).font(KedvioTypography.caption).foregroundStyle(
                        KedvioStyle.secondary)
                    }
                  }.toggleStyle(.checkbox)
                }
                if learned.rules.isEmpty { Text("No new guidelines were suggested.") }
                Button("Review selected changes…") {
                  model.reviewRequest(
                    .learned(snapshotID: learned.snapshotId, rules: task.selectedRules.sorted()))
                }.disabled(task.selectedRules.isEmpty || model.busy)
              }
            }
            if let result = task.result {
              KedvioPanel {
                HStack {
                  Text("Preview").font(KedvioTypography.section)
                  Spacer()
                  Button("Copy") { task.copy() }.disabled(task.busy || task.exporting)
                  Button("Export…", action: export).disabled(task.busy || task.exporting)
                }
                if result.previewIsPartial {
                  Text("First 64 KiB shown; Copy and Export use the complete result.").font(
                    KedvioTypography.caption)
                }
                ScrollView([.horizontal, .vertical]) {
                  Text(verbatim: result.preview).font(.system(.caption, design: .monospaced))
                    .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                }.frame(minHeight: 160, maxHeight: 380)
              }
            }
          }
        }
      }
      if model.managementBusy || model.managementStatus != nil { ManagementBanner(model: model) }
    }.frame(minWidth: 720, minHeight: 540)
      .background(KedvioStyle.canvas).foregroundStyle(KedvioStyle.ink)
      .buttonStyle(KedvioSecondaryButtonStyle()).tint(KedvioStyle.accent)
  }
  private var title: String {
    switch task.kind {
    case .outline: return "Outline a file"
    case .map: return "Map a workspace"
    case .expand: return "Retrieve an artifact"
    default: return "Suggest guidelines"
    }
  }
  private var subtitle: String {
    switch task.kind {
    case .outline:
      return "Lexical declarations, with targeted credential screening. This is not an AST parser."
    case .map:
      return
        "Approximate file dependencies ranked by PageRank. Ambiguous references stay unlinked. Input is limited to 8 MiB and 4,096 entries."
    case .expand:
      return
        "Read only the artifact ID you provide. Retrieval can contain original command output; review it before sharing."
    default:
      return
        "Explicitly reads bounded recent commit subjects and local learning artifacts. Review generated rules before updating your instruction file."
    }
  }
  private func choose() {
    let panel = NSOpenPanel()
    panel.canChooseFiles = task.kind == .outline
    panel.canChooseDirectories = task.kind != .outline
    if panel.runModal() == .OK, let url = panel.url { task.path = url.path }
  }
  private func export() {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = "kedvio-\(task.kind.rawValue).txt"
    if panel.runModal() == .OK, let url = panel.url { task.export(to: url) }
  }
}
