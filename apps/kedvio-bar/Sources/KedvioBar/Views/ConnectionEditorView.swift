import AppKit
import SwiftUI

private final class ConnectionDraft: ObservableObject {
  @Published var executable = ""
  @Published var root = ""
}

/// Editing a connection never replaces the selected CLI until inspection succeeds.
struct ConnectionEditorView: View {
  @ObservedObject var model: AppModel
  @StateObject private var draft = ConnectionDraft()
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      VStack(alignment: .leading, spacing: KedvioSpacing.small) {
        Text("CLI location").font(KedvioTypography.bodyEmphasis)
        TextField("Absolute CLI path", text: $draft.executable)
          .textFieldStyle(.roundedBorder).accessibilityIdentifier("cli-path")
        Button("Choose executable…") {
          let panel = NSOpenPanel()
          panel.canChooseDirectories = false
          panel.allowsMultipleSelection = false
          if panel.runModal() == .OK, let url = panel.url { draft.executable = url.path }
        }
      }
      VStack(alignment: .leading, spacing: KedvioSpacing.small) {
        Text("State directory").font(KedvioTypography.bodyEmphasis)
        TextField("Absolute state-directory path", text: $draft.root).textFieldStyle(.roundedBorder)
        Button("Use another state location…") {
          let panel = NSOpenPanel()
          panel.canChooseDirectories = true
          panel.canChooseFiles = false
          panel.allowsMultipleSelection = false
          if panel.runModal() == .OK, let url = panel.url { draft.root = url.path }
        }
        Text(
          "Use the same state directory as your terminal installation. A terminal-only KEDVIO_ROOT cannot be detected automatically."
        )
        .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      }
      Button(model.selectingConnection ? "Inspecting connection…" : "Inspect and use connection") {
        model.selectConnection(executablePath: draft.executable, rootPath: draft.root)
      }.buttonStyle(KedvioPrimaryButtonStyle())
      Text(
        "Only a CLI you choose is executed. Failed validation preserves your current connection."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
    }
    .disabled(model.busy)
    .onAppear {
      if draft.executable.isEmpty { draft.executable = model.executable }
      if draft.root.isEmpty { draft.root = model.root }
    }
  }
}
