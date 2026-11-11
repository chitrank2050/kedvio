import SwiftUI

struct StorageSettingsView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var settings: SettingsCoordinator
  private var cleanup: MeasurementRequest? {
    guard let days = UInt64(settings.retentionDays), days <= UInt64.max / 86400,
      let mb = UInt64(settings.maxArtifactMb), mb <= UInt64.max / (1024 * 1024)
    else { return nil }
    return .artifacts(days: days, maxMb: mb)
  }
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.content) {
      Text("Storage").font(KedvioTypography.section)
      if let storage = settings.storage {
        KedvioPanel {
          Text(
            "\(storage.artifactCount) saved artifacts · \(ByteCountFormatter.string(fromByteCount: Int64(clamping: storage.artifactBytes), countStyle: .file))"
          )
          .font(KedvioTypography.bodyEmphasis)
          Text(
            "Cleanup is manual. Exact selected files are reviewed and moved into private recovery backups; backup disk space is retained."
          )
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          HStack {
            VStack(alignment: .leading) {
              Text("Keep days").font(KedvioTypography.caption)
              TextField("Days", text: $settings.retentionDays).textFieldStyle(.roundedBorder)
            }
            VStack(alignment: .leading) {
              Text("Active-store limit (MiB)").font(KedvioTypography.caption)
              TextField("MiB", text: $settings.maxArtifactMb).textFieldStyle(.roundedBorder)
            }
          }
          Button("Preview artifact cleanup…") {
            if let cleanup { model.reviewRequest(.measurement(cleanup)) }
          }
          .disabled(cleanup == nil || model.busy)
        }
        DisclosureGroup("Prune aggregate measurements") {
          VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
            Text(
              "Removes aggregate buckets before the supplied timestamp. Tool setup and transcript consent are preserved."
            )
            .font(KedvioTypography.caption)
            TextField("UTC timestamp, for example 2026-01-01T00:00:00Z", text: $settings.before)
              .textFieldStyle(.roundedBorder)
            Button("Review measurement pruning…") {
              model.reviewRequest(.measurement(.prune(before: settings.before)))
            }
            .disabled(settings.before.isEmpty || model.busy)
          }.padding(.top, KedvioSpacing.medium)
        }
      } else {
        Text("Storage totals are unavailable.").foregroundStyle(KedvioStyle.secondary)
      }
    }
  }
}
