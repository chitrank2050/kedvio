import SwiftUI

struct BenchmarkView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var settings: SettingsCoordinator
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      Text("Synthetic benchmark").font(KedvioTypography.section)
      Text(
        "Runs local synthetic CLI and optimizer fixtures for up to two minutes. Uses CPU and memory while running; makes no provider requests or billing measurements."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      if settings.benchmarking {
        ProgressView("Running local fixtures…").controlSize(.small)
        Button("Cancel benchmark") { settings.cancelBenchmark() }
      } else {
        Button("Run benchmark") { settings.runBenchmark(connection: model.currentConnection) }
          .disabled(!model.configured || model.busy)
      }
      if let message = settings.benchmarkMessage { InlineNotice(message: message) }
      if let result = settings.benchmark {
        ForEach(result.rows) { row in
          VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
            Text(row.name).font(KedvioTypography.bodyEmphasis)
            if let unavailable = row.unavailable {
              Text("Unavailable: " + unavailable).font(KedvioTypography.caption)
            } else {
              Text(
                String(
                  format: "%d samples · p50 %.2f ms · p95 %.2f ms", row.samples, row.p50Ms ?? 0,
                  row.p95Ms ?? 0)
              )
              .font(KedvioTypography.caption).monospacedDigit()
            }
          }
        }
        ForEach(result.warnings, id: \.self) { Text($0).font(KedvioTypography.caption) }
      }
    }
  }
}
