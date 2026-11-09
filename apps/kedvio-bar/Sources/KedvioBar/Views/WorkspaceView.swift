import SwiftUI
import UniformTypeIdentifiers

struct WorkspaceView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    GeometryReader { geometry in
      ScrollView {
        VStack(alignment: .leading, spacing: 24) {
          PageHeading(
            title: "Pack context", subtitle: "Prepare focused context. Inspect it. Export when ready.")
          if geometry.size.width >= 740 {
            HStack(alignment: .top, spacing: 20) {
              controls.frame(width: 260)
              preview.frame(height: max(400, geometry.size.height - 160))
            }
          } else {
            controls
            preview.frame(height: 360)
          }
          if let status = model.workspaceStatus {
            InlineNotice(message: status).accessibilityIdentifier("workspace-status")
          }
        }.padding(.horizontal, 32).padding(.vertical, 28).frame(maxWidth: 1100, alignment: .leading)
          .frame(maxWidth: .infinity)
      }
    }.frame(minWidth: 480, minHeight: 500)
  }
  private var controls: some View {
    KedvioPanel {
      VStack(alignment: .leading, spacing: 18) {
        VStack(alignment: .leading, spacing: 12) {
          Image(systemName: "folder").font(.title2).foregroundStyle(.tint)
            .accessibilityHidden(true)
          VStack(alignment: .leading, spacing: 4) {
            Text(model.workspace?.lastPathComponent ?? "Choose a workspace").font(.headline)
            if let workspace = model.workspace {
              SelectablePath(path: workspace.path)
            } else {
              Text("Only the folder you select is packed.").font(.callout).foregroundStyle(
                .secondary)
            }
          }.frame(maxWidth: .infinity, alignment: .leading)
          Button(
            model.workspace == nil ? "Choose folder…" : "Change…", action: chooseWorkspace)
        }.disabled(model.busy)
        Divider()
        VStack(alignment: .leading, spacing: 16) {
          formatPicker
          budgetField
        }.disabled(model.busy)
        if !budgetValid {
          InlineNotice(
            message: "Enter a budget from 1 to 524,288 estimated tokens.",
            symbol: "exclamationmark.circle")
        }
        VStack(alignment: .leading, spacing: 12) {
          if model.artifact == nil {
            packButton.buttonStyle(KedvioPrimaryButtonStyle())
          } else {
            packButton.buttonStyle(KedvioSecondaryButtonStyle())
          }
          if model.packing {
            ProgressView().controlSize(.small)
            Button("Cancel packing") { model.cancelPacking() }
          }
          if model.exporting {
            ProgressView().controlSize(.small)
            Button("Cancel export") { model.cancelExport() }
          }
        }
        Text(
          "Budget is approximate. Credential screening stays enabled; inspect the bundle before sharing."
        )
        .font(.caption).foregroundStyle(KedvioStyle.secondary)
        if !model.configured {
          InlineNotice(message: "Connect a core in Settings before packing.")
        }
      }
    }
  }
  private var budgetValid: Bool { Int(model.budget).map { (1...524288).contains($0) } ?? false }
  private var formatPicker: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Format").font(.caption.weight(.medium)).foregroundStyle(KedvioStyle.secondary)
      Picker("Bundle format", selection: $model.format) {
        ForEach(PackFormat.allCases) { Text($0.rawValue.uppercased()).tag($0) }
      }.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Bundle format")
    }
  }
  private var budgetField: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Estimated token budget").font(.caption.weight(.medium)).foregroundStyle(
        KedvioStyle.secondary)
      TextField("Estimated token budget", text: $model.budget).textFieldStyle(.roundedBorder)
        .accessibilityLabel("Estimated token budget")
    }
  }
  private var packButton: some View {
    Button(model.artifact == nil ? "Pack workspace" : "Pack again") { model.pack() }
      .disabled(!model.configured || model.workspace == nil || model.busy || !budgetValid)
      .keyboardShortcut(.return, modifiers: .command)
  }
  private var preview: some View {
    KedvioPanel {
      VStack(alignment: .leading, spacing: 14) {
        HStack {
          Text("context.\(model.format.fileExtension)").font(.callout.weight(.semibold))
          Spacer()
          if model.artifact != nil {
            Button("Copy") { model.copyBundle() }.disabled(model.busy)
            Button("Export…", action: exportBundle).buttonStyle(KedvioPrimaryButtonStyle())
              .disabled(
                model.busy)
          }
        }
        if let artifact = model.artifact {
          Text(
            artifact.previewIsPartial
              ? "Showing the first 64 KiB. Copy and Export include the full bundle."
              : "Showing the complete bundle."
          )
          .font(.caption).foregroundStyle(KedvioStyle.secondary)
          ScrollView([.vertical, .horizontal]) {
            Text(verbatim: artifact.preview).font(.system(.caption, design: .monospaced))
              .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(14)
          }.background(Color.primary.opacity(0.035), in: RoundedRectangle(cornerRadius: 10))
        } else {
          Spacer(minLength: 0)
          EmptyState(
            title: "Your bundle will appear here",
            message:
              "Choose a folder and pack it to see the result here. Nothing is copied or exported automatically.",
            symbol: "doc.text.magnifyingglass")
          Spacer(minLength: 0)
        }
        if model.artifact != nil {
          Divider()
          HStack {
            Text("Full bundle used for Copy and Export.").font(.caption).foregroundStyle(
              KedvioStyle.secondary)
            Spacer()
            Button("Discard") { model.dismissWorkspace() }.disabled(model.busy)
          }
        }
      }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
  }
  private func chooseWorkspace() {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    if panel.runModal() == .OK, let url = panel.url {
      model.discardArtifact()
      model.workspace = url
    }
  }
  private func exportBundle() {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = "context.\(model.format.fileExtension)"
    panel.canCreateDirectories = true
    if panel.runModal() == .OK, let destination = panel.url { model.export(to: destination) }
  }
}
