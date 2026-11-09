import SwiftUI

/// The retained main window owns navigation and resumable setup.
struct MainView: View {
  @ObservedObject var model: AppModel
  @StateObject private var navigation: AppNavigation
  init(model: AppModel, navigation: AppNavigation) {
    self.model = model
    _navigation = StateObject(wrappedValue: navigation)
  }
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @StateObject private var interaction = NavigationInteraction()
  @Namespace private var selection

  var body: some View {
    HStack(spacing: 0) {
      if !model.showingWelcome {
        VStack(spacing: 0) {
          HStack(spacing: 8) {
            KedvioBrand(compact: true)
          }
          .padding(.horizontal, 16).padding(.top, 20).padding(.bottom, 20)

          // Primary destinations
          VStack(spacing: 2) {
            navigationButton(.overview)
            navigationButton(.integrations)
          }

          Divider().padding(.horizontal, 12).padding(.vertical, 8)

          // Optional tool and secondary destinations
          VStack(spacing: 2) {
            navigationButton(.pack)
          }

          Spacer(minLength: 16)
          navigationButton(.diagnostics)
          navigationButton(.settings)

          // Core-availability indicator
          HStack(spacing: 6) {
            Circle().fill(
              model.inspection.value == nil
                ? KedvioStyle.secondary
                : model.inspection.isStale ? KedvioStyle.warning : KedvioStyle.meter
            )
            .frame(width: 6, height: 6)
            Text(
              model.inspection.value == nil
                ? "No core" : model.inspection.isStale ? "Stale" : "Core available"
            )
            .font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
          }
          .help(
            model.inspection.value == nil
              ? "Core unavailable"
              : model.inspection.isStale ? "Inspection is stale" : "Core available"
          )
          .accessibilityLabel(
            model.inspection.value == nil
              ? "Core unavailable"
              : model.inspection.isStale ? "Inspection is stale" : "Core available"
          )
          .padding(.bottom, 18)
        }
        .frame(width: 176)
        .background { WindowMaterial(material: .sidebar).ignoresSafeArea() }

        Rectangle().fill(KedvioStyle.quietSeparator.opacity(0.5)).frame(width: 1)

      }
      Group {
        if model.showingWelcome {
          FirstRunView(model: model, navigation: navigation) { section, client in
            navigation.select(section, client: client)
          }
        } else {
          VStack(spacing: 0) {
            if navigation.setup.resumeAvailable && navigation.setup.step != .result {
              HStack {
                Text(model.managementBusy ? "Setup operation in progress" : "Setup can be resumed")
                  .font(.system(size: 12))
                Spacer()
                Button("Return to setup") { model.replayWelcome() }.buttonStyle(.borderless)
              }.padding(12).background(KedvioStyle.selected)
            }
            switch navigation.section ?? .overview {
            case .overview:
              DashboardView(
                model: model, showSettings: { navigation.select(.settings) },
                showDiagnostics: { navigation.select(.diagnostics) },
                showIntegrations: { navigation.select(.integrations, client: $0) },
                showWorkspace: { navigation.select(.pack) })
            case .integrations:
              IntegrationsView(
                model: model, focusedClient: navigation.client, requestID: navigation.requestID)
            case .pack: WorkspaceView(model: model)
            case .diagnostics: DiagnosticsView(model: model)
            case .settings: SettingsView(model: model)
            }
          }
        }
      }.frame(maxWidth: .infinity, maxHeight: .infinity)
        .safeAreaInset(edge: .bottom, spacing: 0) {
          if model.managementBusy || model.managementStatus != nil {
            ManagementBanner(model: model)
          }
        }
    }
    .frame(minWidth: 820, minHeight: 600)
    .background(KedvioStyle.canvas)
    .foregroundStyle(KedvioStyle.ink)
    .font(.system(size: 13))
    .buttonStyle(KedvioSecondaryButtonStyle())
    .tint(KedvioStyle.accent)
    .toolbar {
      Button {
        model.refresh()
      } label: {
        Label("Refresh", systemImage: "arrow.clockwise")
      }
      .disabled(!model.configured || model.refreshing)
      .help("Refresh local configuration and recorded results")
      if model.refreshing { ProgressView().controlSize(.small).accessibilityLabel("Refreshing") }
    }
    .sheet(item: $model.managementPreview) { PlanReviewView(model: model, preview: $0) }
    .task { if model.inspection.value == nil { model.refresh() } }
    .onChange(of: model.managementPreview?.id) { _, id in
      if let preview = model.managementPreview,
        navigation.setup.step == .mechanism,
        preview.request.client == navigation.setup.client,
        [.setupClient, .enableOptimizer, .connectMcp].contains(preview.request.action)
      {
        navigation.setup.reviewID = id
        navigation.setup.action = preview.request.action
      }
      if id == nil {
        if navigation.resolveReview() { model.finishWelcome() }
      }
    }
    .onChange(of: model.managementOperation?.id) { _, _ in
      if let operation = model.managementOperation {
        navigation.setup.receiveOperation(id: operation.id, status: operation.status)
      }
    }
    .onChange(of: model.showingWelcome) { _, visible in
      if visible && !model.busy {
        navigation.setup.restartIfCompleted(
          connected: model.inspection.value != nil && !model.inspection.isStale)
      }
    }
    .onChange(of: model.executable) { _, _ in navigation.setup.invalidateReview() }
    .onChange(of: model.root) { _, _ in navigation.setup.invalidateReview() }
    .onChange(of: model.inspection.value?.coreVersion) { _, _ in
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

  private func navigationButton(_ item: AppSection) -> some View {
    let selected = !model.showingWelcome && (navigation.section ?? .overview) == item
    return Button {
      if navigation.request(item, reviewActive: model.managementPreview != nil) {
        model.finishWelcome()
      }
    } label: {
      HStack(spacing: 10) {
        Image(systemName: item.symbol)
          .font(.system(size: 16, weight: selected ? .semibold : .regular))
          .frame(width: 20, alignment: .center)
          .accessibilityHidden(true)
        Text(item.rawValue)
          .font(.system(size: 13, weight: selected ? .semibold : .medium))
          .lineLimit(1)
        Spacer(minLength: 0)
      }
      .padding(.horizontal, 12)
      .frame(maxWidth: .infinity, minHeight: 36)
      .foregroundStyle(selected ? KedvioStyle.ink : KedvioStyle.secondary)
      .background {
        if selected {
          RoundedRectangle(cornerRadius: 8).fill(KedvioStyle.selected)
            .matchedGeometryEffect(id: "navigation", in: selection)
        } else if interaction.hoveredSection == item {
          RoundedRectangle(cornerRadius: 8).fill(KedvioStyle.surface.opacity(0.35))
        }
      }
      .contentShape(RoundedRectangle(cornerRadius: 8))
    }
    .buttonStyle(.plain)
    .padding(.horizontal, 8)
    .onHover { interaction.hoveredSection = $0 ? item : nil }
    .help(item.rawValue)
    .accessibilityAddTraits(selected ? [.isSelected] : [])
  }
}

struct ManagementBanner: View {
  @ObservedObject var model: AppModel
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  var body: some View {
    HStack(alignment: .top, spacing: 12) {
      if model.managementBusy {
        ProgressView().controlSize(.small).padding(.top, 3)
      } else {
        Image(
          systemName: model.managementOperation?.status == "completed"
            ? "checkmark.circle" : "info.circle"
        ).foregroundStyle(KedvioStyle.secondary).padding(.top, 3)
      }
      VStack(alignment: .leading, spacing: 4) {
        Text(
          model.managementBusy
            ? (model.managementCanCancel ? "Applying changes" : "Preparing review")
            : "Operation result"
        ).font(.callout.weight(.semibold))
        if let status = model.managementStatus {
          Text(status).font(.caption).lineLimit(3).textSelection(.enabled).help(status)
        }
      }.frame(maxWidth: .infinity, alignment: .leading)
      if model.managementBusy && model.managementCanCancel {
        Button("Request cancellation") { Task { await model.cancelManagement() } }
      } else if !model.managementBusy {
        Button {
          model.managementStatus = nil
        } label: {
          Image(systemName: "xmark")
        }
        .buttonStyle(.plain).accessibilityLabel("Dismiss operation result")
      }
    }.padding(16).background {
      if reduceTransparency {
        Color(nsColor: .controlBackgroundColor)
      } else {
        Rectangle().fill(.bar)
      }
    }.overlay(alignment: .top) { Divider() }
  }
}

private final class NavigationInteraction: ObservableObject {
  @Published var hoveredSection: AppSection?
}
