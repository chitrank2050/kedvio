import SwiftUI

struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 16) {
        HStack {
          Label("Kedvio", systemImage: "shippingbox.fill").font(.headline)
          Spacer()
          if model.refreshing { ProgressView().controlSize(.small) }
          Button {
            model.refresh()
          } label: {
            Image(systemName: "arrow.clockwise")
          }.disabled(!model.configured || model.refreshing).accessibilityLabel(
            "Refresh local reports")
        }
        StatusPill(
          title: model.inspection.value == nil
            ? "CLI unavailable"
            : model.inspection.isStale ? "Inspection is stale" : "CLI available",
          tone: model.inspection.value == nil
            ? .neutral : model.inspection.isStale ? .warning : .verified)
        if let tokens = model.ordinary.value?.estimatedTokens {
          HStack(alignment: .firstTextBaseline) {
            Text(tokens.formatted()).font(.system(size: 30, weight: .semibold)).monospacedDigit()
            Text("estimated tokens reduced").font(.caption).foregroundStyle(.secondary)
          }
          Text("\(model.ordinary.value?.eventCount ?? 0) recorded events").font(.caption)
            .foregroundStyle(.secondary)
        } else {
          Text("No recorded results available").font(.headline)
          Text(
            "Missing data is not zero. Measurement is optional; configured tools work independently."
          )
          .font(.caption).foregroundStyle(.secondary)
        }
        if let consent = model.inspection.value?.consent.ordinary {
          Text(
            consent == .enabled
              ? "Output measurement enabled"
              : consent == .unavailable
                ? "Measurement consent unavailable" : "Output measurement off"
          )
          .font(.caption).foregroundStyle(.secondary)
        }
        if let error = model.ordinary.error {
          InlineNotice(
            message: (model.ordinary.isStale ? "Stale results. " : "Results unavailable. ") + error)
        }
        if let date = model.ordinary.collectedAt {
          Text("Read \(date.formatted(date: .omitted, time: .shortened))")
            .font(.caption).foregroundStyle(.secondary)
        }
        Divider()
        VStack(alignment: .leading, spacing: 10) {
          Text("Prompt cache").font(.subheadline.weight(.semibold))
          Text("Covered cache-read input share").font(.caption).foregroundStyle(.secondary)
          if let cache = model.cache.value {
            ForEach(cache.clients) { client in
              VStack(alignment: .leading, spacing: 4) {
                HStack {
                  Text(client.client == "codex" ? "Codex" : "Claude Code")
                  Spacer()
                  Text(client.share.map { String(format: "%.1f%%", $0) } ?? "Unavailable")
                    .monospacedDigit()
                }.font(.caption)
                if let share = client.share {
                  ProgressView(value: share, total: 100)
                    .accessibilityLabel("\(client.client) covered cache-read input share")
                }
                Text(client.status.replacingOccurrences(of: "_", with: " "))
                  .font(.caption).foregroundStyle(.secondary)
                if client.partial || client.observations?.coverage.incomplete == true {
                  StatusPill(title: "Partial coverage", tone: .warning)
                }
              }
            }
          } else {
            Text("No cache report available").font(.caption).foregroundStyle(.secondary)
          }
          if let error = model.cache.error {
            InlineNotice(
              message: (model.cache.isStale ? "Stale cache report. " : "Cache unavailable. ")
                + error)
          }
        }
        Divider()
        Text("Integrations").font(.subheadline.weight(.semibold))
        if let core = model.inspection.value {
          ForEach(ClientGroup.group(core.integrations)) { group in
            Button {
              navigate(.integrations, client: group.client)
            } label: {
              HStack {
                Text(group.title).font(.callout.weight(.medium))
                Spacer()
                Text(group.summary).font(.caption).foregroundStyle(.secondary)
                Image(systemName: "chevron.right").font(.caption2)
              }.contentShape(Rectangle())
            }.buttonStyle(.plain).help("Review \(group.title) configuration")
          }
          Text("Configuration does not confirm recent execution.").font(.caption2).foregroundStyle(
            .secondary)
        } else {
          Button("Set up Kedvio…") { navigate(.settings) }
          if let error = model.inspection.error { InlineNotice(message: error) }
        }
        Divider()
        Button {
          navigate(.workspace)
        } label: {
          Label("Pack workspace…", systemImage: "folder")
            .frame(maxWidth: .infinity, alignment: .leading)
        }.disabled(!model.configured || model.busy).buttonStyle(.bordered)
        HStack {
          Button("Show dashboard") { navigate(.dashboard) }.keyboardShortcut("1")
          Spacer()
          Button {
            navigate(.settings)
          } label: {
            Image(systemName: "gearshape")
          }
          .accessibilityLabel("Settings")
          Button("Quit") { NSApp.terminate(nil) }
        }.font(.caption).buttonStyle(.borderless)
      }.padding(18)
    }.frame(width: 360).frame(maxHeight: 640).tint(.mint)
  }
  private func navigate(_ section: AppSection, client: String? = nil) {
    dismiss()
    AppDelegate.current?.showMain(section: section, client: client)
  }
}
