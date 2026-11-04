import SwiftUI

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
      VStack(spacing: 0) {
        KedvioBrand(compact: true, markOnly: true)
          .padding(.top, 24).padding(.bottom, 28)
          .accessibilityLabel("Kedvio")
        VStack(spacing: 8) {
          ForEach([AppSection.dashboard, .integrations, .workspace]) { navigationButton($0) }
        }
        Spacer(minLength: 24)
        VStack(spacing: 8) {
          navigationButton(.diagnostics)
          navigationButton(.settings)
        }
        Circle().fill(
          model.inspection.value == nil
            ? KedvioStyle.secondary
            : model.inspection.isStale ? KedvioStyle.warning : KedvioStyle.meter
        )
        .frame(width: 6, height: 6).padding(.top, 20).padding(.bottom, 22)
        .help(
          model.inspection.value == nil
            ? "Core unavailable"
            : model.inspection.isStale ? "Inspection is stale" : "Core available"
        )
        .accessibilityLabel(
          model.inspection.value == nil
            ? "Core unavailable"
            : model.inspection.isStale ? "Inspection is stale" : "Core available")
      }
      .frame(width: 96)
      .background(KedvioStyle.sidebar.opacity(0.22))
      Rectangle().fill(KedvioStyle.border.opacity(0.5)).frame(width: 1)
      Group {
        if model.showingWelcome {
          FirstRunView(model: model) { section, client in navigation.select(section, client: client)
          }
        } else {
          switch navigation.section ?? .dashboard {
          case .dashboard:
            DashboardView(
              model: model, showSettings: { navigation.select(.settings) },
              showIntegrations: { navigation.select(.integrations, client: $0) },
              showWorkspace: { navigation.select(.workspace) })
          case .integrations:
            IntegrationsView(
              model: model, focusedClient: navigation.client, requestID: navigation.requestID)
          case .workspace: WorkspaceView(model: model)
          case .diagnostics: DiagnosticsView(model: model)
          case .settings: SettingsView(model: model)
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
    .background { WindowMaterial().ignoresSafeArea() }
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
  }
  private func navigationButton(_ item: AppSection) -> some View {
    let selected = !model.showingWelcome && (navigation.section ?? .dashboard) == item
    return Button {
      model.finishWelcome()
      withAnimation(reduceMotion ? nil : .spring(response: 0.28, dampingFraction: 1)) {
        navigation.select(item)
      }
    } label: {
      VStack(spacing: 6) {
        Image(systemName: item.symbol).font(
          .system(size: 21, weight: selected ? .semibold : .regular)
        )
        .frame(height: 25).accessibilityHidden(true)
        Text(item.rawValue).font(.system(size: 10, weight: selected ? .semibold : .medium))
      }
      .foregroundStyle(selected ? KedvioStyle.ink : KedvioStyle.secondary)
      .frame(width: 76, height: 64)
      .background {
        if selected {
          RoundedRectangle(cornerRadius: 16).fill(KedvioStyle.selected)
            .matchedGeometryEffect(id: "navigation", in: selection)
        } else if interaction.hoveredSection == item {
          RoundedRectangle(cornerRadius: 16).fill(KedvioStyle.surface.opacity(0.35))
        }
      }.contentShape(RoundedRectangle(cornerRadius: 16))
    }.buttonStyle(.plain)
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
