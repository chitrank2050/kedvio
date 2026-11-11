import AppKit
import SwiftUI

struct SettingsView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation = .shared
  var navigate: (AppSection, String?) -> Void = { _, _ in }
  /// Mirrors Preferences.appearancePreference via the same UserDefaults key.
  @AppStorage("appearancePreference") private var appearance: String = "system"
  var body: some View {
    ScrollView {
      PageContent(maximumWidth: 800) {
        Text("Your installation, appearance and measurement choices.")
          .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Installation")
          KedvioPanel(inset: 0) {
            VStack(spacing: 0) {
              CLIConnectionView(model: model)
              if model.inspection.value?.managementActions?.contains("link-terminal") == true {
                Divider().padding(.leading, KedvioGeometry.rowTextInset)
                SettingsRow(
                  symbol: "terminal", title: "Terminal command",
                  subtitle: "Optional user-local link"
                ) {
                  Button("Review link…") { model.reviewTerminalLink() }
                    .disabled(model.busy || model.inspection.isStale)
                }
              }
            }
          }
        }.id("installation")
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Appearance")
          KedvioPanel(inset: 0) {
            SettingsRow(
              symbol: "paintbrush", title: "App appearance",
              subtitle: "Applies to all Kedvio windows"
            ) {
              Picker("Appearance", selection: $appearance) {
                Text("System").tag("system")
                Text("Light").tag("light")
                Text("Dark").tag("dark")
              }.labelsHidden().frame(width: 110)
            }
          }
        }.id("appearance")
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionTitle("Refresh")
          KedvioPanel(inset: 0) {
            SettingsRow(
              symbol: "arrow.clockwise", title: "Local reports",
              subtitle: "Manual or every 60 seconds"
            ) {
              Picker("Refresh frequency", selection: $model.automaticRefresh) {
                Text("Manual").tag(false)
                Text("Every 60 seconds").tag(true)
              }.labelsHidden().frame(width: 155)
            }
          }
        }.id("refresh")
        MeasurementSettingsView(model: model, settings: model.settings).id("measurement")
        StorageSettingsView(model: model, settings: model.settings).id("storage")
        if model.settings.loading { ProgressView("Reading local settings…").controlSize(.small) }
        if let message = model.settings.message { InlineNotice(message: message) }
        HStack {
          Button("Measurement details") { navigate(.measurements, nil) }
          Spacer()
          Button("Diagnostics") { navigate(.diagnostics, nil) }
        }.id("support")
        HStack {
          Text("New to Kedvio?").foregroundStyle(KedvioStyle.secondary)
          Spacer()
          Button("Getting started…") { model.replayWelcome() }.disabled(model.busy)
        }.font(KedvioTypography.caption)
        if let error = model.connectionError {
          InlineNotice(message: error, symbol: "exclamationmark.circle")
        }
        DisclosureGroup("Advanced") {
          VStack(alignment: .leading, spacing: KedvioSpacing.page) {
            BenchmarkView(model: model, settings: model.settings)
            Divider()
            Text("Remove managed integrations").font(KedvioTypography.section)
            Text(
              "Review removal for selected clients. Preserves measurements and unowned customizations. Native plugins require their own explicit client CLI removal in Tools first."
            )
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            ForEach(ClientGroup.group(model.inspection.value?.integrations ?? [])) { group in
              Toggle(
                group.title,
                isOn: Binding(
                  get: { model.settings.removalClients.contains(group.client) },
                  set: { selected in
                    if selected {
                      model.settings.removalClients.insert(group.client)
                    } else {
                      model.settings.removalClients.remove(group.client)
                    }
                  })
              ).toggleStyle(.checkbox)
            }
            Button("Review selected removal…") {
              model.reviewRequest(.removeManaged(clients: model.settings.removalClients.sorted()))
            }
            .disabled(model.settings.removalClients.isEmpty || model.busy)
            OperationHistoryView(operations: model.visibleOperations)
          }.padding(.top, KedvioSpacing.content)
        }.id("advanced")

      }
    }.task { refreshSettings() }
      .onChange(of: model.refreshing) { _, refreshing in if !refreshing { refreshSettings() } }
      .scrollPosition(
        id: Binding(
          get: { navigation.scrollAnchors[.settings] },
          set: { navigation.scrollAnchors[.settings] = $0 }))
  }
  private func sectionTitle(_ title: String) -> some View {
    Text(title).font(KedvioTypography.section)
      .foregroundStyle(KedvioStyle.ink).accessibilityAddTraits(.isHeader)
  }
  private func refreshSettings() {
    guard model.configured, !model.busy,
      model.inspection.value?.managementActions?.contains("query-measurement-settings") == true
    else { return }
    model.settings.refresh(connection: model.currentConnection)
  }
}
