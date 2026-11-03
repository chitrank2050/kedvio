import SwiftUI

struct MainView: View {
  @ObservedObject var model: AppModel
  @StateObject private var navigation: AppNavigation
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  init(model: AppModel, navigation: AppNavigation) {
    self.model = model
    _navigation = StateObject(wrappedValue: navigation)
  }
  var body: some View {
    NavigationSplitView {
      VStack(alignment: .leading, spacing: 0) {
        Label("Kedvio", systemImage: "shippingbox.fill")
          .font(.system(size: 20, weight: .semibold)).padding(.horizontal, 20).padding(
            .vertical, 24)
        List(selection: $navigation.section) {
          Section {
            ForEach([AppSection.dashboard, .integrations, .workspace]) { item in
              Label(item.rawValue, systemImage: item.symbol).tag(item).padding(.vertical, 5)
            }
          }
          Section("Tools") {
            ForEach([AppSection.diagnostics, .settings]) { item in
              Label(item.rawValue, systemImage: item.symbol).tag(item).padding(.vertical, 5)
            }
          }
        }.listStyle(.sidebar).scrollContentBackground(.hidden)
        VStack(alignment: .leading, spacing: 5) {
          Label(
            model.inspection.value == nil
              ? "CLI unavailable"
              : model.inspection.isStale ? "Inspection is stale" : "CLI available",
            systemImage: "cpu"
          )
          .font(.caption.weight(.medium))
          if let core = model.inspection.value {
            Text("Kedvio \(core.coreVersion)").font(.caption).foregroundStyle(.secondary)
          }
          Text("Local by design").font(.caption).foregroundStyle(.secondary)
        }.padding(20)
      }
      .navigationSplitViewColumnWidth(min: 190, ideal: 190, max: 230)
      .background {
        if reduceTransparency {
          Color(nsColor: .windowBackgroundColor)
        } else {
          Rectangle().fill(.bar)
        }
      }
    } detail: {
      Group {
        switch navigation.section ?? .dashboard {
        case .dashboard:
          DashboardView(
            model: model, showSettings: { navigation.section = .settings },
            showIntegrations: { navigation.select(.integrations, client: $0) },
            showWorkspace: { navigation.select(.workspace) })
        case .integrations:
          IntegrationsView(
            model: model, focusedClient: navigation.client, requestID: navigation.requestID)
        case .workspace: WorkspaceView(model: model)
        case .diagnostics: DiagnosticsView(model: model)
        case .settings: SettingsView(model: model)
        }
      }.frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(nsColor: .windowBackgroundColor))
        .safeAreaInset(edge: .bottom, spacing: 0) {
          if model.managementBusy || model.managementStatus != nil {
            ManagementBanner(model: model)
          }
        }
    }
    .frame(minWidth: 820, minHeight: 600)
    .tint(.mint)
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
        ).foregroundStyle(.secondary).padding(.top, 3)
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
