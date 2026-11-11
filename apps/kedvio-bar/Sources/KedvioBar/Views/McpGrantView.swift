import SwiftUI

/// Grants belong to this client connection; opening the editor never mutates configuration.
struct McpGrantView: View {
  @ObservedObject var model: AppModel
  let client: String
  let unavailable: Bool
  let showsReview: Bool
  @ObservedObject private var grant: ConnectionGrant
  init(model: AppModel, client: String, unavailable: Bool, showsReview: Bool = true) {
    self.model = model
    self.client = client
    self.unavailable = unavailable
    self.showsReview = showsReview
    grant = model.grant(for: client)
  }
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      Text("Workspace access").font(KedvioTypography.section)
      Text(
        "Choose one to eight folders for read-only access. The MCP entry is stored in this client’s global settings."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      ForEach(grant.roots, id: \.path) { root in SelectablePath(path: root.path) }
      Button(grant.roots.isEmpty ? "Choose folders…" : "Change folders…") {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = true
        panel.message = "Choose one to eight workspace folders for read-only MCP access."
        if panel.runModal() == .OK { grant.roots = panel.urls }
      }
      if grant.roots.count > 8 {
        InlineNotice(
          message: "Select at most eight folders before reviewing.",
          symbol: "exclamationmark.circle")
      }
      DisclosureGroup("Optional artifact access") {
        VStack(alignment: .leading, spacing: KedvioSpacing.small) {
          TextField("Immutable artifact IDs", text: $grant.artifactIds).textFieldStyle(
            .roundedBorder)
          Text("Only these exact IDs are granted. Leave empty for no artifact access.")
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }.padding(.top, 8)
      }.font(KedvioTypography.body)
      if showsReview {
        Button("Review connection…") {
          model.mcpArtifactIds = grant.artifactIds
          model.reviewIntegration(.connectMcp, client: client, roots: grant.roots)
        }.disabled(grant.roots.isEmpty || grant.roots.count > 8)
      }
    }.padding(KedvioSpacing.content).background(
      KedvioStyle.canvas, in: RoundedRectangle(cornerRadius: KedvioGeometry.surfaceRadius)
    )
    .disabled(unavailable)
  }
}
