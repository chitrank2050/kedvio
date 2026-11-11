import SwiftUI

struct ToolsView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  @ObservedObject private var tools: ToolsCoordinator
  let open: (AppSection, String?) -> Void
  init(model: AppModel, navigation: AppNavigation, open: @escaping (AppSection, String?) -> Void) {
    self.model = model
    self.navigation = navigation
    self.open = open
    tools = model.tools
  }
  private var groups: [ClientGroup] {
    ClientGroup.group(model.inspection.value?.integrations ?? [])
  }
  var body: some View {
    ScrollView {
      PageContent {
        if let id = navigation.route.toolID {
          if let tool = tools.snapshot?.tools.first(where: { $0.id == id }) {
            ToolDetailView(model: model, tools: tools, tool: tool)
          } else {
            InlineNotice(
              message: "This tool is not in the selected CLI's current catalog. Refresh or go back."
            )
          }
        } else if let client = navigation.client,
          let group = groups.first(where: { $0.client == client }),
          let core = model.inspection.value
        {
          ClientIntegrationView(model: model, group: group, core: core)
          if let snapshot = tools.snapshot {
            catalog(snapshot.tools.filter { $0.clients.contains(where: { $0.client == client }) })
          }
        } else {
          HStack(alignment: .top) {
            PageHeading(
              title: "Tools", subtitle: "Connect a client, then add only the capabilities you need."
            )
            Spacer()
            Button("Refresh") { refresh() }.disabled(model.busy || tools.loading)
          }
          if model.inspection.value == nil {
            InlineNotice(message: "Connect a CLI to inspect and manage your tools.")
            Button("Connect CLI") { open(.settings, nil) }
          } else {
            clientList
            if let snapshot = tools.snapshot {
              catalog(snapshot.tools)
            } else if !tools.loading {
              Text(
                "Catalog discovery requires a CLI advertising query-tools. Existing integration controls remain available above."
              ).foregroundStyle(KedvioStyle.secondary)
            }
          }
        }
        if tools.loading { ProgressView("Reading local tool configuration…").controlSize(.small) }
        if let message = tools.message { InlineNotice(message: message) }
        if tools.stale {
          Text("Catalog results are stale. Refresh before reviewing changes.").font(
            KedvioTypography.caption
          ).foregroundStyle(KedvioStyle.secondary)
        }
        if navigation.setup.resumeAvailable { Button("Resume setup") { model.replayWelcome() } }
      }.scrollTargetLayout()
    }.scrollPosition(
      id: Binding(
        get: { navigation.scrollAnchors[.tools] }, set: { navigation.scrollAnchors[.tools] = $0 })
    )
    .task { if tools.snapshot == nil || tools.stale { refresh() } }
    .onChange(of: model.refreshing) { _, refreshing in if !refreshing { refresh() } }
  }
  private var clientList: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      Text("Your clients").font(KedvioTypography.section)
      KedvioPanel(inset: 0) {
        VStack(spacing: 0) {
          ForEach(groups) { group in
            Button {
              open(.integrations, group.client)
            } label: {
              HStack(spacing: KedvioSpacing.medium) {
                ClientGlyph(client: group.client)
                VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
                  Text(group.title).font(KedvioTypography.bodyEmphasis)
                  Text(group.summary).font(KedvioTypography.caption).foregroundStyle(
                    KedvioStyle.secondary)
                }
                Spacer()
                Image(systemName: "chevron.right").font(KedvioTypography.caption)
              }.padding(KedvioSpacing.content).contentShape(Rectangle())
            }.buttonStyle(KedvioRowButtonStyle()).id(group.id)
            if group.id != groups.last?.id { Divider().padding(.horizontal, KedvioSpacing.content) }
          }
        }
      }
    }
  }
  private func catalog(_ items: [ToolSnapshot]) -> some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      Text("Catalog capabilities").font(KedvioTypography.section)
      Text(
        "Recorded ownership is not live activity. Native plugin versions remain managed by their client."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      KedvioPanel(inset: 0) {
        VStack(spacing: 0) {
          ForEach(items) { tool in
            Button {
              _ = navigation.request(
                AppRoute(destination: .tools, toolID: tool.id),
                reviewActive: model.managementPreview != nil)
            } label: {
              HStack(spacing: KedvioSpacing.medium) {
                KedvioIcon(symbol: "wrench.and.screwdriver", tint: KedvioStyle.secondary)
                VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
                  Text(tool.name).font(KedvioTypography.bodyEmphasis)
                  Text(
                    tool.currentVersion.map { "Recorded version \($0)" }
                      ?? (tool.ownership == "missing"
                        ? "Available to add" : "\(tool.ownership.capitalized) ownership")
                  )
                  .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
                }
                Spacer()
                Image(systemName: "chevron.right").font(KedvioTypography.caption)
              }.padding(KedvioSpacing.content).contentShape(Rectangle())
            }.buttonStyle(KedvioRowButtonStyle()).disabled(
              tools.stale || model.inspection.isStale || model.busy)
            if tool.id != items.last?.id { Divider().padding(.horizontal, KedvioSpacing.content) }
          }
        }
      }
    }.id("catalog")
  }
  private func refresh() {
    guard !tools.loading, !model.inspection.isStale,
      model.inspection.value?.managementActions?.contains("query-tools") == true
    else { return }
    tools.refresh(model.currentConnection)
  }
}
