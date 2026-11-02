import SwiftUI

struct OverviewView: View {
  @ObservedObject var model: AppModel
  @Environment(\.openWindow) private var openWindow
  var body: some View {
    VStack(alignment: .leading, spacing: 18) {
      HStack {
        Label("Kedvio", systemImage: "shippingbox").font(.title2.weight(.semibold))
        Spacer()
        if model.refreshing {
          ProgressView().controlSize(.small).accessibilityLabel("Refreshing reports")
        }
        Button {
          openWindow(id: "settings")
          NSApp.activate(ignoringOtherApps: true)
        } label: {
          Image(systemName: "gearshape")
        }.help("CLI and refresh settings").accessibilityLabel("Settings")
      }
      Text("Local context, ready to use.").foregroundStyle(.secondary)
      Button {
        openWindow(id: "workspace")
        NSApp.activate(ignoringOtherApps: true)
      } label: {
        Label("Pack a workspace", systemImage: "folder.badge.plus").frame(maxWidth: .infinity)
      }.buttonStyle(.borderedProminent).controlSize(.large)
      if !model.configured {
        Text(
          "Choose your Kedvio CLI in Settings. Workspace packing works without usage collection."
        )
        .font(.callout).foregroundStyle(.secondary)
      }
      GroupBox("Estimated command-output reduction") {
        VStack(alignment: .leading, spacing: 6) {
          if let report = model.ordinary.value {
            Text(
              report.estimatedTokens.map { "\($0.formatted()) estimated tokens saved" }
                ?? "Token estimate unavailable"
            )
            .font(.headline)
            Text("Ledger: \(report.ledgerStatus) · \(report.eventCount.formatted()) events")
            Text("Reported input: \(report.measuredInput.map { $0.formatted() } ?? "unavailable")")
            Text(
              "Reported output: \(report.measuredOutput.map { $0.formatted() } ?? "unavailable")")
            if let dollars = report.estimatedUSD {
              Text("CLI cost estimate: \(NSDecimalNumber(decimal: dollars).stringValue) USD")
              if let rate = report.costPerMillion {
                Text(
                  "Assumes \(NSDecimalNumber(decimal: rate).stringValue) USD per million estimated tokens"
                )
                .font(.caption).foregroundStyle(.secondary)
              }
            }
          } else {
            Text("No report loaded")
          }
          Text(
            "Estimates describe recorded output reduction, not provider invoices or current context capacity."
          )
          .font(.caption).foregroundStyle(.secondary)
          freshness(model.ordinary)
        }.frame(maxWidth: .infinity, alignment: .leading).padding(4)
      }
      GroupBox("Observed prompt-cache usage") {
        VStack(alignment: .leading, spacing: 10) {
          if let report = model.cache.value {
            ForEach(report.clients) { client in
              VStack(alignment: .leading, spacing: 3) {
                HStack {
                  Text(client.client == "codex" ? "Codex" : "Claude Code").fontWeight(.medium)
                  Spacer()
                  Text(client.share.map { String(format: "%.1f%%", $0) } ?? "Unavailable")
                    .monospacedDigit()
                }
                Text("Consent: \(client.status.replacingOccurrences(of: "_", with: " "))")
                if let observation = client.observations {
                  Text(
                    "Input \(count(observation.counts.input)) · read \(count(observation.counts.read)) · write \(count(observation.counts.write)) · output \(count(observation.counts.output))"
                  )
                  if client.partial || observation.coverage.incomplete {
                    Text("Partial coverage").foregroundStyle(.orange)
                  }
                  Text("Collected: \(observation.refreshedAt ?? "not yet")")
                }
              }.font(.caption)
            }
          } else {
            Text("No cache report loaded")
          }
          Text(
            "Covered cache-read input share; not a request hit rate or live KV-memory meter. Opening this app enables no collection."
          )
          .font(.caption).foregroundStyle(.secondary)
          freshness(model.cache)
        }.frame(maxWidth: .infinity, alignment: .leading).padding(4)
      }
      HStack {
        Button("Refresh") { model.refresh() }.disabled(!model.configured || model.refreshing)
        Button("Diagnostics") {
          model.runDiagnostics()
          openWindow(id: "diagnostics")
          NSApp.activate(ignoringOtherApps: true)
        }
        .disabled(!model.configured || model.diagnosticBusy)
        Button("Dashboard") { model.openDashboard() }.disabled(!model.configured)
        Spacer()
        Button("Quit") { NSApp.terminate(nil) }
      }.controlSize(.small)
      if let version = model.version { Text(version).font(.caption2).foregroundStyle(.secondary) }
      if let error = model.actionError { Text(error).font(.caption).foregroundStyle(.red) }
    }
    .padding(20).frame(width: 410)
  }
  private func count(_ value: UInt64?) -> String { value.map { $0.formatted() } ?? "unknown" }
  @ViewBuilder private func freshness<T>(_ outcome: ReportOutcome<T>) -> some View {
    if let error = outcome.error {
      Text((outcome.isStale ? "Stale · " : "Unavailable · ") + error).font(.caption)
        .foregroundStyle(.orange)
    }
    if let date = outcome.collectedAt {
      Text("Report read \(date.formatted(date: .omitted, time: .standard))").font(.caption2)
        .foregroundStyle(.secondary)
    }
  }
}
