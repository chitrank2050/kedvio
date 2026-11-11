import SwiftUI

/// A persistent app-owned session presented through the menu-bar panel.
struct MenuRootView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  @Environment(\.dismiss) private var dismiss
  var availableScreen: CGSize? = nil
  @StateObject private var hostScreen = PanelScreenState()
  var openPack: () -> Void = {}
  var openContextTask: (AppTask) -> Void = { _ in }
  private var section: AppSection { navigation.section ?? .overview }

  private var layout: MenuPanelLayout {
    MenuPanelLayout(available: availableScreen ?? hostScreen.size)
  }

  var body: some View {
    VStack(spacing: 0) {
      VStack(spacing: 0) {
        header
        PanelNavigationView(
          destination: navigation.route.destination, usesGrid: layout.usesGrid,
          reviewActive: model.managementPreview != nil
        ) { destination in
          if navigation.request(
            AppRoute(destination: destination), reviewActive: model.managementPreview != nil)
          {
            if model.showingWelcome {
              navigation.setup.resumeAvailable = true
              model.showingWelcome = false
            }
          }
        }
      }.background { WindowMaterial() }
      Divider()
      taskContent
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
      if id == nil && navigation.resolveReview(), model.showingWelcome {
        navigation.setup.resumeAvailable = true
        model.showingWelcome = false
      }
    }
    .onChange(of: model.managementOperation?.id) { _, _ in synchronizeSetup() }
    .onChange(of: model.managementOperation?.status) { _, _ in synchronizeSetup() }
    .onChange(of: model.showingWelcome) { _, visible in
      if visible && !model.busy {
        navigation.setup.restartIfCompleted(
          connected: model.inspection.value != nil && !model.inspection.isStale)
      }
    }
    .onChange(of: model.executable) { _, _ in
      navigation.setup.bindConnection(executable: model.executable, root: model.root)
    }
    .onChange(of: model.root) { _, _ in
      navigation.setup.bindConnection(executable: model.executable, root: model.root)
    }
    .onChange(of: model.inspection.value?.coreVersion) { _, _ in synchronizeSetup() }
    .onChange(of: model.inspection.value?.executable) { _, _ in synchronizeSetup() }
  }

  private var taskContent: some View {
    VStack(spacing: 0) {
      if let preview = model.managementPreview {
        PlanReviewView(model: model, preview: preview, compact: true)
      } else if model.showingWelcome {
        FirstRunView(model: model, navigation: navigation, compact: true, open: navigate)
      } else {
        switch section {
        case .overview:
          HomeView(
            model: model, navigation: navigation, openSection: navigate,
            resumeSetup: navigation.setup.resumeAvailable && navigation.setup.step != .result
              ? { model.replayWelcome() } : nil)
        case .context, .pack:
          ContextView(
            model: model, navigation: navigation, openPack: { navigate(.pack, nil) },
            openTask: { task in
              dismiss()
              openContextTask(task)
            })
        case .integrations: integrations
        case .settings: SettingsView(model: model, navigation: navigation, navigate: navigate)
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
      if navigation.canGoBack {
        Button {
          navigation.goBack()
        } label: {
          Image(systemName: "chevron.left").frame(
            width: KedvioGeometry.controlHeight, height: KedvioGeometry.controlHeight)
        }.buttonStyle(.borderless).accessibilityLabel("Back")
          .keyboardShortcut(.leftArrow, modifiers: .command)
      }
      if navigation.canGoBack {
        Text(
          ClientGroup.group(model.inspection.value?.integrations ?? []).first(where: {
            $0.client == navigation.client
          })?.title ?? section.rawValue
        ).font(KedvioTypography.toolbar)
      } else {
        KedvioBrand(compact: true)
      }
      Spacer()
      Button(
        model.inspection.value == nil
          ? "Connect CLI" : model.inspection.isStale ? "Refresh needed" : "CLI connected"
      ) {
        navigate(.settings, nil)
      }.buttonStyle(.borderless).font(KedvioTypography.caption)
        .disabled(model.managementPreview != nil)
      if model.refreshing { ProgressView().controlSize(.small) }
      Button {
        model.refresh()
      } label: {
        Image(systemName: "arrow.clockwise").frame(
          width: KedvioGeometry.controlHeight, height: KedvioGeometry.controlHeight)
      }.buttonStyle(.borderless).disabled(!model.configured || model.refreshing)
        .accessibilityLabel("Refresh local reports")
      Menu {
        Button("Diagnostics") { navigate(.diagnostics, nil) }.disabled(
          model.managementPreview != nil)
        Divider()
        Button("Quit Kedvio") { NSApp.terminate(nil) }.keyboardShortcut("q")
      } label: {
        Image(systemName: "ellipsis").frame(width: 32, height: 32)
      }.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("More actions")
    }.padding(.horizontal, 20).padding(.vertical, KedvioSpacing.small)
  }

  private var integrations: some View {
    ToolsView(model: model, navigation: navigation, open: navigate)
  }

  private func navigate(_ section: AppSection, _ client: String?) {
    if section.requiresWindow {
      dismiss()
      openPack()
    } else if navigation.request(
      section, client: client, reviewActive: model.managementPreview != nil)
    {
      if model.showingWelcome {
        navigation.setup.resumeAvailable = true
        model.showingWelcome = false
      }
    }
  }

  private func synchronizeSetup() {
    navigation.setup.bindConnection(executable: model.executable, root: model.root)
    if let preview = model.managementPreview,
      navigation.setup.step == .capabilities || navigation.setup.step == .review
    {
      let capability: String?
      switch preview.request.action {
      case .enableOptimizer: capability = "optimizer"
      case .connectMcp: capability = "workspace_mcp"
      case .installTool: capability = preview.request.toolId.map { "tool:" + $0 }
      default: capability = nil
      }
      if let capability,
        preview.request.client == navigation.setup.client
          || preview.request.clients?.contains(navigation.setup.client ?? "") == true
      {
        navigation.setup.beginReview(
          capability: capability, id: preview.id, action: preview.request.action)
      }
    }
    if let operation = model.managementOperation {
      navigation.setup.receiveOperation(id: operation.id, status: operation.status)
    }
    if model.managementPreview == nil, !model.managementBusy, navigation.setup.step == .review {
      navigation.setup.invalidateReview()
    }
    if model.showingWelcome, navigation.setup.step == .connection, !model.selectingConnection,
      model.inspection.value != nil, !model.inspection.isStale
    {
      navigation.setup.step = .client
    }
  }
}
