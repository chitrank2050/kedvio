import SwiftUI

/// A persistent app-owned session presented through the menu-bar panel.
struct MenuRootView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  @Environment(\.dismiss) private var dismiss
  var availableScreen: CGSize? = nil
  @StateObject private var hostScreen = PanelScreenState()
  var openPack: () -> Void = {}
  private var section: AppSection { navigation.section ?? .overview }

  private var layout: MenuPanelLayout {
    MenuPanelLayout(available: availableScreen ?? hostScreen.size)
  }

  var body: some View {
    Group {
      if layout.usesRail {
        HStack(spacing: 0) {
          navigationBar(compact: false)
          Divider()
          taskContent
        }
      } else {
        VStack(spacing: 0) {
          navigationBar(compact: true)
          Divider()
          taskContent
        }
      }
    }
    .frame(width: layout.size.width, height: layout.size.height)
    .background(KedvioStyle.canvas)
    .background { PanelScreenReader { hostScreen.size = $0 }.frame(width: 0, height: 0) }
    .foregroundStyle(KedvioStyle.ink)
    .font(KedvioTypography.body)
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

  private func navigationBar(compact: Bool) -> some View {
    PanelNavigationView(
      section: section, compact: compact, reviewActive: model.managementPreview != nil,
      packUnavailable: !model.configured || model.busy, navigate: navigate
    )
    .background { WindowMaterial() }
  }

  private var taskContent: some View {
    VStack(spacing: 0) {
      if let preview = model.managementPreview {
        PlanReviewView(model: model, preview: preview, compact: true)
      } else if model.showingWelcome {
        FirstRunView(model: model, navigation: navigation, compact: true, open: navigate)
      } else {
        header
        Divider()
        switch section {
        case .overview, .pack:
          MenuSummaryView(
            model: model, openSection: navigate,
            resumeSetup: navigation.setup.resumeAvailable && navigation.setup.step != .result
              ? { model.replayWelcome() } : nil)
        case .integrations: integrations
        case .settings: SettingsView(model: model)
        case .diagnostics: DiagnosticsView(model: model)
        case .measurements:
          ScrollView {
            PageContent {
              Text("Local estimates and observed cache usage.")
                .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
              OverviewView(model: model)
            }
          }
        }
      }
      if model.managementBusy || model.managementStatus != nil {
        ManagementBanner(model: model)
      }
    }.frame(maxWidth: .infinity, maxHeight: .infinity).background(KedvioStyle.canvas)
  }

  private var header: some View {
    HStack(spacing: KedvioSpacing.medium) {
      if section == .integrations && navigation.client != nil {
        Button {
          navigate(.integrations, nil)
        } label: {
          Image(systemName: "chevron.left").frame(
            width: KedvioGeometry.controlHeight, height: KedvioGeometry.controlHeight)
        }.buttonStyle(.borderless).accessibilityLabel("All integrations")
          .keyboardShortcut(.leftArrow, modifiers: .command)
      }
      Text(section == .pack ? "Overview" : section.rawValue)
        .font(KedvioTypography.toolbar).accessibilityAddTraits(.isHeader)
      Spacer()
      Text(
        model.inspection.value == nil
          ? "Core unavailable" : model.inspection.isStale ? "Stale inspection" : "Local core"
      )
      .font(KedvioTypography.detail).foregroundStyle(KedvioStyle.secondary)
      if model.refreshing { ProgressView().controlSize(.small) }
      Button {
        model.refresh()
      } label: {
        Image(systemName: "arrow.clockwise").frame(
          width: KedvioGeometry.controlHeight, height: KedvioGeometry.controlHeight)
      }.buttonStyle(.borderless).disabled(!model.configured || model.refreshing)
        .accessibilityLabel("Refresh local reports")
    }.padding(.horizontal, 20).padding(.vertical, KedvioSpacing.small)
  }

  private var integrations: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: KedvioSpacing.page) {
        if model.inspection.isStale {
          InlineNotice(message: "Inspection is stale. Refresh before reviewing changes.")
        }
        if let core = model.inspection.value {
          let groups = ClientGroup.group(core.integrations)
          if let group = groups.first(where: { $0.client == navigation.client }) {
            ClientIntegrationView(model: model, group: group, core: core)
          } else {
            Text("Choose a tool to review its configuration and workspace access.")
              .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
            KedvioPanel(inset: 4) {
              VStack(spacing: 0) {
                ForEach(groups) { group in
                  Button {
                    navigate(.integrations, group.client)
                  } label: {
                    HStack(spacing: KedvioSpacing.medium) {
                      ClientGlyph(client: group.client)
                      Text(group.title).fontWeight(.medium)
                      Spacer()
                      Text(group.summary).font(KedvioTypography.caption).foregroundStyle(
                        KedvioStyle.secondary)
                      Image(systemName: "chevron.right").font(KedvioTypography.caption)
                    }.padding(.horizontal, KedvioSpacing.content).padding(
                      .vertical, KedvioSpacing.medium
                    ).contentShape(Rectangle())
                  }.buttonStyle(KedvioRowButtonStyle())
                }
              }
            }
          }
          Text(
            "Changes are reviewed before applying. Configuration does not establish recent activity."
          )
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        } else {
          Text("Connect your CLI first").font(KedvioTypography.section)
          Text("Install the bundled core or select a trusted command in Settings.")
          Button("Connection settings") { navigate(.settings, nil) }
        }
        if navigation.setup.resumeAvailable && navigation.setup.step != .result {
          Button("Resume setup") { model.replayWelcome() }
        }
      }.padding(KedvioSpacing.page).frame(maxWidth: .infinity, alignment: .leading)
    }
  }

  private func navigate(_ section: AppSection, _ client: String?) {
    if section.requiresWindow {
      dismiss()
      openPack()
    } else if navigation.request(
      section, client: client, reviewActive: model.managementPreview != nil)
    {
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
