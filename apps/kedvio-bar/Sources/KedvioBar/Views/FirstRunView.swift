import SwiftUI

/// A resumable setup task that uses the same inspected, reviewed operations as Integrations.
struct FirstRunView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  var compact = false
  let open: (AppSection, String?) -> Void
  private var step: SetupSession.Step { navigation.setup.step }
  private var groups: [ClientGroup] {
    ClientGroup.group(model.inspection.value?.integrations ?? [])
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        if !compact { KedvioBrand(compact: true) }
        Text("Setup").font(KedvioTypography.toolbar)
        Spacer()
        Text(stepLabel).font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      }.frame(minHeight: KedvioGeometry.controlHeight)
        .padding(.horizontal, KedvioSpacing.page).padding(.vertical, KedvioSpacing.small)
      Divider()
      ScrollView {
        VStack(alignment: .leading, spacing: KedvioSpacing.section) {
          PageHeading(title: title, subtitle: subtitle)
          switch step {
          case .connection: connection
          case .client: clients
          case .mechanism:
            if let core = model.inspection.value,
              let group = groups.first(where: { $0.client == navigation.setup.client })
            {
              ClientIntegrationView(
                model: model, group: group, core: core, showHeading: false)
            } else {
              InlineNotice(message: "Refresh the connection before continuing setup.")
            }
          case .result:
            KedvioPanel {
              VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
                Label("Configuration verified", systemImage: "checkmark.circle")
                  .foregroundStyle(KedvioStyle.accent)
                Text(navigation.setup.action?.title ?? "Client configuration")
                  .fontWeight(.semibold)
                Text("Activity has not been observed by this setup task.")
                Text(
                  "Start a new client session to use the configured mechanism. Your CLI and integrations work when this app is closed."
                )
                .foregroundStyle(KedvioStyle.secondary)
                Text("Measurement consent was not changed.").foregroundStyle(KedvioStyle.secondary)
              }.font(KedvioTypography.body)
            }
          }
        }.frame(maxWidth: 680, alignment: .leading).padding(KedvioSpacing.page)
          .frame(maxWidth: .infinity)
      }
      Divider()
      HStack(spacing: KedvioSpacing.medium) {
        if step == .client || step == .mechanism {
          Button("Back") {
            navigation.setup.invalidateReview()
            navigation.setup.step = step == .mechanism ? .client : .connection
          }.disabled(model.busy)
        }
        if step != .result {
          Button(model.busy ? "Return to Overview" : "Skip for now") { finish(.overview) }
            .buttonStyle(.borderless)
        }
        Spacer()
        switch step {
        case .connection:
          Button("Choose a client") { navigation.setup.step = .client }
            .buttonStyle(KedvioPrimaryButtonStyle())
            .disabled(
              model.inspection.value == nil || model.inspection.isStale || model.refreshing
                || model.busy)
        case .client:
          Button("Choose mechanism") { navigation.setup.step = .mechanism }
            .buttonStyle(KedvioPrimaryButtonStyle())
            .disabled(navigation.setup.client == nil || model.busy)
        case .mechanism:
          if !compact {
            Text("Review a supported mechanism above.").font(KedvioTypography.caption)
              .foregroundStyle(KedvioStyle.secondary)
          }
        case .result:
          Button("Set up another client") {
            navigation.setup.restartIfCompleted(
              connected: model.inspection.value != nil && !model.inspection.isStale)
          }.buttonStyle(.borderless)
          Button("Overview") { finish(.overview) }.buttonStyle(KedvioPrimaryButtonStyle())
        }
      }.padding(.horizontal, KedvioSpacing.page).padding(.vertical, 16)
    }
  }
  private var title: String {
    switch step {
    case .connection: return "Connect your CLI"
    case .client: return "Choose a client"
    case .mechanism:
      return
        "Set up \(groups.first(where: { $0.client == navigation.setup.client })?.title ?? "your client")"
    case .result: return "Your setup was verified"
    }
  }
  private var subtitle: String {
    switch step {
    case .connection:
      return
        "Kedvio uses an independent local CLI. Review an installation or explicitly trust an existing command."
    case .client: return "Select where you want to use Kedvio. Measurement stays separate."
    case .mechanism: return "Choose a supported mechanism and review its effects before applying."
    case .result: return "Configuration and observed activity are different."
    }
  }
  private var stepLabel: String {
    switch step {
    case .connection: return "1 · Connection"
    case .client: return "2 · Client"
    case .mechanism: return "3 · Mechanism"
    case .result: return "Verified result"
    }
  }
  private var connection: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      OnboardingView(model: model)
      if model.inspection.value == nil {
        ForEach(model.existingEngines, id: \.path) { candidate in
          KedvioPanel {
            VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
              Text("Detected CLI · not yet trusted").font(KedvioTypography.section)
              SelectablePath(path: candidate.path)
              Button("Trust and inspect this CLI") { model.selectExistingEngine(candidate) }
                .disabled(model.busy)
            }
          }
        }
        Button("Choose a trusted CLI…") {
          let panel = NSOpenPanel()
          panel.canChooseDirectories = false
          panel.canChooseFiles = true
          panel.allowsMultipleSelection = false
          panel.message = "Select a trusted Kedvio executable to run for inspection."
          if panel.runModal() == .OK, let url = panel.url { model.selectExistingEngine(url) }
        }.disabled(model.busy)
      }
      if let error = model.connectionError { InlineNotice(message: error) }
      if model.selectingConnection {
        ProgressView("Validating the proposed connection…").controlSize(.small)
      }
      if model.refreshing { ProgressView("Inspecting the selected CLI…").controlSize(.small) }
      if let error = model.inspection.error { InlineNotice(message: error) }
    }
  }
  private var clients: some View {
    KedvioPanel(inset: 0) {
      VStack(spacing: 0) {
        ForEach(groups) { group in
          Button {
            navigation.setup.client = group.client
            navigation.setup.invalidateReview()
          } label: {
            HStack(spacing: KedvioSpacing.medium) {
              ClientGlyph(client: group.client)
              VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
                Text(group.title).fontWeight(.semibold)
                Text(group.summary).font(KedvioTypography.caption).foregroundStyle(
                  KedvioStyle.secondary)
              }
              Spacer()
              Image(
                systemName: navigation.setup.client == group.client
                  ? "checkmark.circle.fill" : "circle"
              )
              .foregroundStyle(KedvioStyle.accent)
            }.padding(KedvioSpacing.content).contentShape(Rectangle())
          }.buttonStyle(KedvioRowButtonStyle()).accessibilityAddTraits(
            navigation.setup.client == group.client ? [.isSelected] : [])
          if group.id != groups.last?.id { Divider().padding(.horizontal, 16) }
        }
      }
    }
  }
  private func finish(_ destination: AppSection) {
    navigation.setup.resumeAvailable = model.busy || (step != .connection && step != .result)
    model.finishWelcome()
    open(destination, nil)
  }
}
