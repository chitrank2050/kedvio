import SwiftUI

/// A persistent app-owned session presented through the menu-bar panel.
struct MenuRootView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  var openPack: () -> Void = {}
  private var section: AppSection { navigation.section ?? .overview }

  var body: some View {
    VStack(spacing: 0) {
      if let preview = model.managementPreview {
        PlanReviewView(model: model, preview: preview, compact: true)
      } else if model.showingWelcome {
        FirstRunView(model: model, navigation: navigation, compact: true, open: navigate)
      } else if section == .overview || section == .pack {
        MenuSummaryView(
          model: model, openSection: navigate, embedded: true,
          resumeSetup: navigation.setup.resumeAvailable && navigation.setup.step != .result
            ? { model.replayWelcome() } : nil)
      } else {
        header
        Divider()
        switch section {
        case .integrations: integrations
        case .settings: SettingsView(model: model)
        case .diagnostics: DiagnosticsView(model: model)
        case .measurements:
          ScrollView {
            PageContent {
              PageHeading(title: "Measurements", subtitle: "Local estimates and observed cache usage.")
              OverviewView(model: model)
            }
          }
        default: EmptyView()
        }
      }
      if model.managementBusy || model.managementStatus != nil {
        ManagementBanner(model: model)
      }
    }
    .frame(width: 400, height: min(640, max(240, (NSScreen.main?.visibleFrame.height ?? 704) - 64)))
    .background { WindowMaterial(material: .popover) }
    .foregroundStyle(KedvioStyle.ink)
    .font(.system(size: 13))
    .buttonStyle(KedvioSecondaryButtonStyle())
    .tint(KedvioStyle.accent)
    .task {
      synchronizeSetup()
      if model.inspection.value == nil && !model.refreshing { model.refresh() }
    }
    .onChange(of: model.managementPreview?.id) { _, id in
      synchronizeSetup()
      if id == nil && navigation.resolveReview() { model.finishWelcome() }
    }
    .onChange(of: model.managementOperation?.id) { _, _ in synchronizeSetup() }
    .onChange(of: model.showingWelcome) { _, visible in
      if visible && !model.busy {
        navigation.setup.restartIfCompleted(
          connected: model.inspection.value != nil && !model.inspection.isStale)
      }
    }
    .onChange(of: model.executable) { _, _ in navigation.setup.invalidateReview() }
    .onChange(of: model.root) { _, _ in navigation.setup.invalidateReview() }
    .onChange(of: model.inspection.value?.coreVersion) { _, _ in synchronizeSetup() }
  }

  private var header: some View {
    HStack(spacing: 12) {
      Button {
        navigate(section == .integrations && navigation.client != nil ? .integrations : .overview, nil)
      } label: {
        Label(
          section == .integrations && navigation.client != nil ? "Integrations" : "Overview",
          systemImage: "chevron.left")
      }.buttonStyle(.borderless).keyboardShortcut(.leftArrow, modifiers: .command)
      Spacer()
      Text(section.rawValue).font(.system(size: 13, weight: .semibold))
      Spacer()
      Button { model.refresh() } label: {
        Image(systemName: "arrow.clockwise")
      }.buttonStyle(.borderless).disabled(!model.configured || model.refreshing)
        .accessibilityLabel("Refresh local reports")
    }.padding(16)
  }

  private var integrations: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 16) {
        if model.inspection.isStale {
          InlineNotice(message: "Inspection is stale. Refresh before reviewing changes.")
        }
        if let core = model.inspection.value {
          let groups = ClientGroup.group(core.integrations)
          if let group = groups.first(where: { $0.client == navigation.client }) {
            ClientIntegrationView(model: model, group: group, core: core)
          } else {
            Text("Choose a client").font(.system(size: 20, weight: .semibold))
            KedvioPanel(inset: 4) {
              VStack(spacing: 0) {
                ForEach(groups) { group in
                  Button { navigate(.integrations, group.client) } label: {
                    HStack(spacing: 12) {
                      ClientGlyph(client: group.client)
                      Text(group.title).fontWeight(.medium)
                      Spacer()
                      Text(group.summary).font(.caption).foregroundStyle(KedvioStyle.secondary)
                      Image(systemName: "chevron.right").font(.caption)
                    }.padding(10).contentShape(Rectangle())
                  }.buttonStyle(.plain)
                }
              }
            }
          }
          Text("Changes are reviewed before applying. Configuration does not establish recent activity.")
            .font(.caption).foregroundStyle(KedvioStyle.secondary)
        } else {
          Text("Connect your CLI first").font(.headline)
          Text("Install the bundled core or select a trusted command in Settings.")
          Button("Connection settings") { navigate(.settings, nil) }
        }
        if navigation.setup.resumeAvailable && navigation.setup.step != .result {
          Button("Resume setup") { model.replayWelcome() }
        }
      }.padding(16).frame(maxWidth: .infinity, alignment: .leading)
    }
  }

  private func navigate(_ section: AppSection, _ client: String?) {
    if section.requiresWindow {
      openPack()
    } else if navigation.request(section, client: client, reviewActive: model.managementPreview != nil) {
      model.finishWelcome()
    }
  }

  private func synchronizeSetup() {
    if let preview = model.managementPreview,
      navigation.setup.step == .mechanism,
      preview.request.client == navigation.setup.client,
      [.setupClient, .enableOptimizer, .connectMcp].contains(preview.request.action)
    {
      navigation.setup.reviewID = preview.id
      navigation.setup.action = preview.request.action
    }
    if let operation = model.managementOperation {
      navigation.setup.receiveOperation(id: operation.id, status: operation.status)
    }
    if model.showingWelcome && !model.welcomeWasCompleted,
      navigation.setup.step == .connection, !model.inspection.isStale,
      ClientGroup.group(model.inspection.value?.integrations ?? []).contains(where: {
        $0.configuredCount > 0
      })
    {
      model.finishWelcome()
    }
  }
}
