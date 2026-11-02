import SwiftUI
import UniformTypeIdentifiers

struct WorkspaceView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      HStack {
        VStack(alignment: .leading) {
          Text("Pack a workspace").font(.title2.weight(.semibold))
          Text("Prepare context. Inspect it. Export when ready.").foregroundStyle(.secondary)
        }
        Spacer()
        Image(systemName: "shippingbox").font(.largeTitle).foregroundStyle(.tint)
          .accessibilityHidden(true)
      }
      GroupBox {
        VStack(alignment: .leading, spacing: 12) {
          HStack {
            Text(model.workspace?.path ?? "No workspace selected").lineLimit(2).textSelection(
              .enabled)
            Spacer()
            Button("Choose folder…") {
              let panel = NSOpenPanel()
              panel.canChooseDirectories = true
              panel.canChooseFiles = false
              if panel.runModal() == .OK, let url = panel.url {
                model.discardArtifact()
                model.workspace = url
              }
            }
          }
          HStack {
            Picker("Format", selection: $model.format) {
              ForEach(PackFormat.allCases) { Text($0.rawValue.uppercased()).tag($0) }
            }.frame(width: 230)
            TextField("Estimated token budget", text: $model.budget).textFieldStyle(.roundedBorder)
              .frame(width: 190)
          }
          Text(
            "Budget uses an approximation, not an exact model tokenizer. Credential screening stays enabled; review the bundle before sharing."
          )
          .font(.caption).foregroundStyle(.secondary)
        }.padding(6)
      }.disabled(model.busy)
      HStack {
        Button("Pack workspace") { model.pack() }.buttonStyle(.borderedProminent)
          .disabled(!model.configured || model.workspace == nil || model.busy)
          .keyboardShortcut(.return, modifiers: .command)
        if model.packing {
          ProgressView().controlSize(.small)
          Button("Cancel") { model.cancelPacking() }
        }
        if model.exporting {
          ProgressView().controlSize(.small)
          Text("Exporting…")
          Button("Cancel export") { model.cancelExport() }
        }
      }
      if let status = model.workspaceStatus {
        Text(status).font(.callout).accessibilityIdentifier("workspace-status")
      }
      if let artifact = model.artifact {
        HStack {
          Text(
            artifact.previewIsPartial ? "Preview · first 64 KiB only" : "Preview · complete bundle"
          ).font(.headline)
          Spacer()
          Button("Copy full bundle") { model.copyBundle() }.disabled(model.busy)
          Button("Export…") {
            let panel = NSSavePanel()
            panel.nameFieldStringValue = "context.\(model.format.fileExtension)"
            panel.canCreateDirectories = true
            if panel.runModal() == .OK, let destination = panel.url {
              model.export(to: destination)
            }
          }.disabled(model.busy)
        }
        ScrollView([.vertical, .horizontal]) {
          Text(verbatim: artifact.preview).font(.system(.caption, design: .monospaced))
            .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(12)
        }.background(.background.secondary).clipShape(RoundedRectangle(cornerRadius: 8))
      } else {
        ContentUnavailableView(
          "Your bundle will appear here", systemImage: "doc.text.magnifyingglass",
          description: Text(
            "Nothing is copied or saved until you explicitly choose it. Files remain in their original data format."
          )
        )
        .frame(maxWidth: .infinity, maxHeight: .infinity)
      }
    }.padding(24).frame(minWidth: 720, minHeight: 550)
      .onChange(of: model.format) { _, _ in model.discardArtifact() }
      .onChange(of: model.budget) { _, _ in model.discardArtifact() }
      .onDisappear { model.dismissWorkspace() }
  }
}
