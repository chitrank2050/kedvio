import SwiftUI

/// Continuous setup records each selected capability's actual reviewed result.
struct FirstRunView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  @ObservedObject private var tools: ToolsCoordinator
  var compact = false
  let open: (AppSection, String?) -> Void
  init(
    model: AppModel, navigation: AppNavigation, compact: Bool = false,
    open: @escaping (AppSection, String?) -> Void
  ) {
    self.model = model
    self.navigation = navigation
    self.compact = compact
    self.open = open
    tools = model.tools
  }
  private var session: SetupSession { navigation.setup }
  private var groups: [ClientGroup] {
    ClientGroup.group(model.inspection.value?.integrations ?? [])
  }
  private var options: [SetupCapability] {
    SetupCapability.options(
      client: session.client ?? "", core: model.inspection.value, tools: tools.snapshot)
  }
  private var next: SetupCapability? {
    session.remainingCapabilities.first.flatMap { id in options.first { $0.id == id } }
  }
  private var nextRequest: NativeManagementRequest? {
    guard let client = session.client, let next else { return nil }
    let grant = model.grant(for: client)
    return next.request(
      client: client, roots: grant.roots, artifacts: grant.artifactIds,
      executable: tools.clientExecutables[client] ?? "")
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Text("Set up Kedvio").font(KedvioTypography.toolbar)
        Spacer()
        Text(stepLabel).font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      }.padding(.horizontal, KedvioSpacing.page).padding(.vertical, KedvioSpacing.medium)
      Divider()
      ScrollView {
        PageContent {
          PageHeading(title: title, subtitle: subtitle)
          switch session.step {
          case .connection: CLIConnectionView(model: model)
          case .client: clientChoices
          case .capabilities: capabilities
          case .review:
            InlineNotice(
              message:
                "The selected change is ready for review. Cancelling returns to your choices.")
          case .result: result
          }
        }
      }
      Divider()
      footer
    }.task(id: model.inspection.value?.executable) { refreshCatalog() }
  }
  private var clientChoices: some View {
    KedvioPanel(inset: 0) {
      VStack(spacing: 0) {
        ForEach(groups) { group in
          Button {
            if navigation.setup.client != group.client {
              navigation.setup.selectedCapabilities = []
              navigation.setup.completedCapabilities = [:]
            }
            navigation.setup.client = group.client
          } label: {
            HStack(spacing: KedvioSpacing.medium) {
              ClientGlyph(client: group.client)
              VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
                Text(group.title).fontWeight(.semibold)
                Text(group.summary).font(KedvioTypography.caption).foregroundStyle(
                  KedvioStyle.secondary)
              }
              Spacer()
              Image(systemName: session.client == group.client ? "checkmark.circle.fill" : "circle")
            }.padding(KedvioSpacing.content).contentShape(Rectangle())
          }.buttonStyle(KedvioRowButtonStyle()).accessibilityAddTraits(
            session.client == group.client ? [.isSelected] : [])
          if group.id != groups.last?.id { Divider().padding(.horizontal, KedvioSpacing.content) }
        }
      }
    }
  }
  private var capabilities: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      if tools.loading { ProgressView("Reading the selected CLI's catalog…").controlSize(.small) }
      if let message = tools.message { InlineNotice(message: message) }
      ForEach(options) { capability in
        Toggle(
          isOn: Binding(
            get: { session.selectedCapabilities.contains(capability.id) },
            set: { selected in
              if selected {
                navigation.setup.selectedCapabilities.append(capability.id)
              } else {
                navigation.setup.selectedCapabilities.removeAll { $0 == capability.id }
              }
            })
        ) {
          VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
            Text(capability.title).font(KedvioTypography.bodyEmphasis)
            Text(
              capability.configured ? capability.detail + " Manage it in Tools." : capability.detail
            )
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            if !capability.available && !capability.configured {
              Text("Unavailable for this connection; inspect the client in Tools.").font(
                KedvioTypography.caption)
            }
          }
        }.toggleStyle(.checkbox).disabled(
          !capability.available || session.completedCapabilities[capability.id] != nil)
      }
      if session.remainingCapabilities.contains(where: { id in
        !options.contains { $0.id == id && $0.available }
      }) {
        InlineNotice(
          message:
            "A selected capability is now configured or unavailable. Clear unavailable choices to continue; already completed receipts are preserved."
        )
        Button("Clear unavailable choices") {
          navigation.setup.selectedCapabilities.removeAll { id in
            session.completedCapabilities[id] == nil
              && !options.contains { $0.id == id && $0.available }
          }
        }
      }
      if session.selectedCapabilities.contains("workspace_mcp"), let client = session.client {
        McpGrantView(model: model, client: client, unavailable: model.busy, showsReview: false)
      }
      if options.contains(where: {
        session.selectedCapabilities.contains($0.id) && $0.requiresClientExecutable
      }), let client = session.client {
        ClientExecutablePicker(client: client, tools: tools)
      }
      Text(
        "Each selected capability has its own review. Existing configuration and measurement consent are preserved."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
    }
  }
  private var result: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      Label(
        session.lastStatus == "completed"
          ? "Selected change verified" : "This change needs attention",
        systemImage: session.lastStatus == "completed"
          ? "checkmark.circle" : "exclamationmark.circle"
      )
      .font(KedvioTypography.section)
      Text(
        "\(session.completedCapabilities.count) of \(session.selectedCapabilities.count) selected capabilities completed."
      )
      if session.lastStatus != "completed" {
        Text("Some effects may have committed. Read the operation result before retrying.")
          .foregroundStyle(KedvioStyle.secondary)
      }
      Text(
        "Configuration is not observed activity. The CLI and integrations work independently of this app."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
    }
  }
  private var footer: some View {
    HStack {
      if session.step == .client || session.step == .capabilities {
        Button("Back") { navigation.setup.step = session.step == .client ? .connection : .client }
      }
      Button("Skip for now") { finish() }.buttonStyle(.borderless)
      Spacer()
      switch session.step {
      case .connection:
        Button("Continue") { navigation.setup.step = .client }.disabled(
          model.inspection.value == nil || model.inspection.isStale)
      case .client:
        Button("Choose capabilities") {
          navigation.setup.step = .capabilities
          refreshCatalog()
        }.disabled(session.client == nil)
      case .capabilities:
        if let next {
          Button("Review \(next.title)…") {
            if let request = nextRequest { model.reviewRequest(request) }
          }
          .buttonStyle(KedvioPrimaryButtonStyle()).disabled(nextRequest == nil)
        } else {
          Button("Done") { finish() }.buttonStyle(KedvioPrimaryButtonStyle())
        }
      case .review: EmptyView()
      case .result:
        if !session.remainingCapabilities.isEmpty {
          Button("Continue setup") {
            navigation.setup.continueSelection()
            refreshCatalog()
          }
        }
        Button("Done") { finish() }.buttonStyle(KedvioPrimaryButtonStyle())
      }
    }.padding(KedvioSpacing.content).disabled(model.busy)
  }
  private var title: String {
    switch session.step {
    case .connection: return "Your CLI, connected"
    case .client: return "Choose your coding client"
    case .capabilities: return "Choose what you need"
    case .review: return "Review this change"
    case .result:
      return session.lastStatus == "completed" ? "Ready for the next step" : "Review the result"
    }
  }
  private var subtitle: String {
    switch session.step {
    case .connection: return "Install the independent CLI or use the one you already have."
    case .client: return "Your current configuration stays intact."
    case .capabilities: return "Optional capabilities, with a separate review for each change."
    case .review: return "Only the displayed effects will be requested."
    case .result: return "Completed changes remain applied; pending choices are still yours."
    }
  }
  private var stepLabel: String {
    switch session.step {
    case .connection: return "1 · CLI"
    case .client: return "2 · Client"
    case .capabilities: return "3 · Capabilities"
    case .review: return "4 · Review"
    case .result: return "Result"
    }
  }
  private func refreshCatalog() {
    if model.inspection.value?.managementActions?.contains("query-tools") == true,
      !model.inspection.isStale, !tools.loading
    {
      tools.refresh(model.currentConnection)
    }
  }
  private func finish() {
    navigation.setup.resumeAvailable = !session.remainingCapabilities.isEmpty
    model.finishWelcome()
    open(.overview, nil)
  }
}
