import SwiftUI

enum AppSection: String, CaseIterable, Identifiable {
  case dashboard = "Dashboard"
  case integrations = "Integrations"
  case workspace = "Workspace tools"
  case diagnostics = "Diagnostics"
  case settings = "Settings"
  var id: String { rawValue }
  var symbol: String {
    switch self {
    case .dashboard: return "square.grid.2x2"
    case .integrations: return "point.3.connected.trianglepath.dotted"
    case .workspace: return "folder"
    case .diagnostics: return "stethoscope"
    case .settings: return "gearshape"
    }
  }
}

final class AppNavigation: ObservableObject {
  @Published var section: AppSection?
  init(section: AppSection) { self.section = section }
}

struct MainView: View {
  @ObservedObject var model: AppModel
  @StateObject private var navigation: AppNavigation
  init(model: AppModel, section: AppSection = .dashboard) {
    self.model = model
    _navigation = StateObject(wrappedValue: AppNavigation(section: section))
  }
  var body: some View {
    NavigationSplitView {
      List(AppSection.allCases, selection: $navigation.section) { item in
        Label(item.rawValue, systemImage: item.symbol).tag(item)
      }.navigationTitle("Kedvio").navigationSplitViewColumnWidth(min: 175, ideal: 195)
    } detail: {
      switch navigation.section ?? .dashboard {
      case .dashboard:
        DashboardView(
          model: model, showSettings: { navigation.section = .settings },
          showIntegrations: { navigation.section = .integrations })
      case .integrations:
        IntegrationsView(model: model)
      case .workspace: WorkspaceView(model: model)
      case .diagnostics:
        ScrollView {
          VStack(alignment: .leading, spacing: 16) {
            Text("Diagnostics").font(.largeTitle.bold())
            Button("Run diagnostics") { model.runDiagnostics() }
              .disabled(!model.configured || model.diagnosticBusy)
            if model.diagnosticBusy { ProgressView("Checking selected installation…") }
            Text(model.diagnostics ?? "Run an explicit check of the selected installation.")
              .textSelection(.enabled)
          }.padding(24).frame(maxWidth: .infinity, alignment: .leading)
        }
      case .settings: SettingsView(model: model)
      }
    }
    .frame(minWidth: 850, minHeight: 620)
    .toolbar {
      Button {
        model.refresh()
      } label: {
        Label("Refresh", systemImage: "arrow.clockwise")
      }
      .disabled(!model.configured || model.refreshing)
      if model.refreshing { ProgressView().controlSize(.small) }
    }
    .sheet(item: $model.managementPreview) { preview in
      PlanReviewView(model: model, preview: preview)
    }
    .task { if model.inspection.value == nil { model.refresh() } }
  }
}

struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Label("Kedvio", systemImage: "shippingbox").font(.headline)
      Text(
        model.inspection.value == nil
          ? "Engine connection not verified"
          : model.inspection.isStale ? "Inspection is stale" : "Engine connected"
      )
      .foregroundStyle(.secondary)
      Text("Configuration and recorded results are in Dashboard.").font(.caption)
      Button("Open Kedvio") {
        AppDelegate.current?.showMain()
      }.buttonStyle(.borderedProminent)
      HStack {
        Button("Refresh") { model.refresh() }.disabled(!model.configured || model.refreshing)
        Spacer()
        Button("Quit") { NSApp.terminate(nil) }
      }
    }.padding(18).frame(width: 290)
  }
}
