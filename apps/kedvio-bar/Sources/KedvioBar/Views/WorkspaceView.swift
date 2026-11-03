import SwiftUI
import UniformTypeIdentifiers

struct WorkspaceView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    GeometryReader { geometry in
      ScrollView {
        VStack(alignment: .leading, spacing: 24) {
          PageHeading(
            title: "Workspace", subtitle: "Prepare focused context. Inspect it. Export when ready.")
          KedvioPanel {
            VStack(alignment: .leading, spacing: 18) {
              HStack(spacing: 14) {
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
              ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: 20) {
                  formatPicker.frame(minWidth: 220)
                  budgetField.frame(width: 180)
                }
                VStack(alignment: .leading, spacing: 16) {
                  formatPicker
                  budgetField
                }
              }.disabled(model.busy)
              if !budgetValid {
                InlineNotice(
                  message: "Enter a budget from 1 to 524,288 estimated tokens.",
                  symbol: "exclamationmark.circle")
              }
              HStack(spacing: 12) {
                if model.artifact == nil {
                  packButton.buttonStyle(.borderedProminent)
                } else {
                  packButton.buttonStyle(.bordered)
                }
                if model.artifact != nil {
                  Button("Discard bundle") { model.dismissWorkspace() }.disabled(model.busy)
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
              .font(.caption).foregroundStyle(.secondary)
              if !model.configured {
                InlineNotice(message: "Connect a core in Settings before packing.")
              }
            }
          }
          if let status = model.workspaceStatus {
            InlineNotice(message: status).accessibilityIdentifier("workspace-status")
          }
          preview.frame(height: max(280, geometry.size.height - 380))
        }.padding(28).frame(maxWidth: 1160, alignment: .leading).frame(maxWidth: .infinity)
      }
    }.frame(minWidth: 480, minHeight: 500)
  }
  private var budgetValid: Bool { Int(model.budget).map { (1...524288).contains($0) } ?? false }
  private var formatPicker: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Format").font(.caption.weight(.medium)).foregroundStyle(.secondary)
      Picker("Bundle format", selection: $model.format) {
        ForEach(PackFormat.allCases) { Text($0.rawValue.uppercased()).tag($0) }
      }.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Bundle format")
    }
  }
  private var budgetField: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Estimated token budget").font(.caption.weight(.medium)).foregroundStyle(.secondary)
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
          Text("Bundle preview").font(.headline)
          Spacer()
          if model.artifact != nil {
            Button("Copy full bundle") { model.copyBundle() }.disabled(model.busy)
            Button("Export…", action: exportBundle).buttonStyle(.borderedProminent).disabled(
              model.busy)
          }
        }
        if let artifact = model.artifact {
          Text(
            artifact.previewIsPartial
              ? "Showing the first 64 KiB. Copy and Export include the full bundle."
              : "Showing the complete bundle."
          )
          .font(.caption).foregroundStyle(.secondary)
          ScrollView([.vertical, .horizontal]) {
            Text(verbatim: artifact.preview).font(.system(.caption, design: .monospaced))
              .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(14)
          }.background(Color.primary.opacity(0.035), in: RoundedRectangle(cornerRadius: 10))
        } else {
          Spacer(minLength: 0)
          EmptyState(
            title: "Your context, ready to inspect",
            message:
              "Choose a folder and pack it to see the result here. Nothing is copied or exported automatically.",
            symbol: "doc.text.magnifyingglass")
          Spacer(minLength: 0)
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
