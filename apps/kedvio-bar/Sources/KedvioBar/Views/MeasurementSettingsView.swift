import AppKit
import SwiftUI

struct MeasurementSettingsView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var settings: SettingsCoordinator
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      HStack {
        Text("Measurement").font(KedvioTypography.section)
        Spacer()
        Button("Refresh settings") { settings.refresh(connection: model.currentConnection) }
          .disabled(model.busy || settings.loading)
      }
      Text(
        "Collection is optional and independent for each source. Ordinary report refresh never reads raw transcripts."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      if let measurement = settings.measurement {
        KedvioPanel {
          SettingsRow(
            symbol: "line.3.horizontal.decrease", title: "Output recording",
            subtitle: measurement.outputRecording
              ? "Enabled · local aggregate counts" : "Off · optimization still works"
          ) {
            Button(measurement.outputRecording ? "Review disable…" : "Review enable…") {
              model.reviewRequest(.measurement(.recording(!measurement.outputRecording)))
            }
          }
          Button("Review output count reset…") {
            model.reviewRequest(.measurement(.reset(target: "output", includeRTK: false)))
          }
          if !measurement.rtkResetAvailable {
            Text(
              measurement.rtkResetUnavailableReason ?? "External RTK history reset is unavailable."
            )
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          }
        }
        transcript("claude", title: "Claude prompt cache", snapshot: measurement.claude)
        transcript("codex", title: "Codex prompt cache", snapshot: measurement.codex)
      } else if !settings.loading {
        InlineNotice(
          message: "Measurement settings are unavailable. Connect a compatible CLI and refresh.")
      }
    }.disabled(model.busy)
  }
  private func transcript(_ client: String, title: String, snapshot: TranscriptSettingsSnapshot)
    -> some View
  {
    KedvioPanel {
      VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
        HStack {
          Text(title).font(KedvioTypography.section)
          Spacer()
          Text(snapshot.report.map { $0.enabled ? "Enabled" : "Off" } ?? "Unavailable")
            .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }
        if let error = snapshot.error { InlineNotice(message: error) }
        if let report = snapshot.report {
          Text(
            "\(report.accepted) accepted observations · last read: \(report.refreshedAt ?? "never")"
          )
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }
        HStack(alignment: .top) {
          TextField(
            "Explicit transcript folder",
            text: Binding(
              get: { settings.sourceDrafts[client] ?? "" },
              set: { settings.sourceDrafts[client] = $0 })
          )
          .textFieldStyle(.roundedBorder)
          Button("Choose…") { choose(client) }
        }
        if snapshot.sourceRoot == nil {
          Text(
            "No recoverable source path is recorded. Choose it explicitly; Kedvio will not search your conversations."
          )
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }
        Picker(
          "History to include",
          selection: Binding(
            get: { settings.histories[client] ?? "new" }, set: { settings.histories[client] = $0 })
        ) {
          Text("New observations only").tag("new")
          Text("Include existing history").tag("existing")
        }
        Text(
          "Enable establishes consent and may baseline selected history. Read observations explicitly to ingest counts. No transcript text is stored in metrics."
        )
        .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        ViewThatFits(in: .horizontal) {
          HStack { controls(client, snapshot: snapshot) }
          VStack(alignment: .leading) { controls(client, snapshot: snapshot) }
        }
      }
    }
  }
  @ViewBuilder private func controls(_ client: String, snapshot: TranscriptSettingsSnapshot)
    -> some View
  {
    Button(snapshot.report?.enabled == true ? "Review source / history…" : "Review enable…") {
      if let request = settings.enableRequest(client: client) {
        model.reviewRequest(.measurement(request))
      }
    }.disabled(settings.enableRequest(client: client) == nil)
    if snapshot.report?.enabled == true {
      Button("Read observations…") {
        if let request = settings.refreshRequest(client: client) {
          model.reviewRequest(.measurement(request))
        }
      }.disabled(settings.enableRequest(client: client) == nil)
      Button("Disable…") { model.reviewRequest(.measurement(.disable(client: client))) }
    }
    Button("Reset counts…") {
      model.reviewRequest(.measurement(.reset(target: client, includeRTK: false)))
    }
    .disabled(snapshot.report == nil)
  }
  private func choose(_ client: String) {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    if panel.runModal() == .OK, let url = panel.url { settings.sourceDrafts[client] = url.path }
  }
}
