import SwiftUI

struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  let openSection: (AppSection, String?) -> Void
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        KedvioBrand(compact: true)
        Spacer()
        if model.refreshing { ProgressView().controlSize(.small) }
        Button {
          model.refresh()
        } label: {
          Image(systemName: "arrow.clockwise")
        }
        .buttonStyle(.bordered).disabled(!model.configured || model.refreshing)
        .accessibilityLabel("Refresh local reports")
      }.padding(18)
      Divider()
      ScrollView {
        VStack(alignment: .leading, spacing: 16) {
          Label(
            model.inspection.value == nil
              ? "CLI unavailable"
              : model.inspection.isStale ? "Inspection is stale" : "CLI available",
            systemImage: model.inspection.isStale ? "exclamationmark.circle" : "cpu"
          ).font(.caption).foregroundStyle(.secondary)
          if let tokens = model.ordinary.value?.estimatedTokens {
            HStack(alignment: .top, spacing: 14) {
              VStack(alignment: .leading, spacing: 7) {
                Text("Output reduction").font(.caption.weight(.semibold))
                Text(
                  tokens.formatted(
                    .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
                      Locale(identifier: "en_US")))
                )
                .font(.system(size: 32, weight: .semibold)).monospacedDigit()
                .help(tokens.formatted() + " estimated tokens reduced")
                Text("estimated tokens").font(.caption).foregroundStyle(.secondary)
              }.frame(maxWidth: .infinity, alignment: .leading)
              Divider()
              cacheSummary.frame(maxWidth: .infinity, alignment: .leading)
            }.fixedSize(horizontal: false, vertical: true)
          } else {
            VStack(alignment: .leading, spacing: 7) {
              Text("No recorded results yet").font(.system(size: 18, weight: .semibold))
              Text("Missing data is not zero. Configured tools work independently of measurement.")
                .font(.caption).foregroundStyle(.secondary)
              Button("Measurement settings…") { navigate(.settings) }
                .font(.caption).buttonStyle(.borderless)
            }
            if let cache = model.cache.value,
              cache.clients.allSatisfy({
                $0.share == nil && !$0.partial && $0.observations?.coverage.incomplete != true
              }),
              !model.cache.isStale
            {
              VStack(alignment: .leading, spacing: 4) {
                Text("Prompt cache").font(.caption.weight(.semibold))
                Text(
                  cache.clients.map {
                    ($0.client == "codex" ? "Codex" : "Claude") + ": "
                      + $0.status.replacingOccurrences(of: "_", with: " ")
                  }.joined(separator: " · ")
                )
                .font(.caption).foregroundStyle(.secondary)
              }
            } else {
              cacheSummary
            }
          }
          if model.ordinary.value?.estimatedTokens != nil,
            let consent = model.inspection.value?.consent.ordinary
          {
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
              message: (model.ordinary.isStale ? "Stale results. " : "Results unavailable. ")
                + error)
          }
          if let date = model.ordinary.collectedAt {
            Text("Read \(date.formatted(date: .omitted, time: .shortened))")
              .font(.caption2).foregroundStyle(.secondary)
          }
          Divider()
          Text("Integrations").font(.headline)
          if let core = model.inspection.value {
            VStack(spacing: 0) {
              let groups = ClientGroup.group(core.integrations)
              ForEach(groups.filter { ["claude", "codex", "opencode"].contains($0.client) }) {
                group in
                clientRow(group)
              }
              let additional = groups.filter {
                !["claude", "codex", "opencode"].contains($0.client)
              }
              if !additional.isEmpty {
                DisclosureGroup("More clients (\(additional.count))") {
                  ForEach(additional) { group in clientRow(group) }
                }.font(.caption).padding(.vertical, 8)
              }
            }
            Text("Configuration does not confirm recent execution.")
              .font(.caption2).foregroundStyle(.secondary)
          } else {
            Button("Set up Kedvio…") { navigate(.settings) }
            if let error = model.inspection.error { InlineNotice(message: error) }
          }
        }.padding(18)
      }
      Divider()
      VStack(spacing: 14) {
        Button {
          navigate(.workspace)
        } label: {
          HStack {
            Image(systemName: "folder")
            Text("Pack workspace…").fontWeight(.medium)
            Spacer()
            Image(systemName: "chevron.right").font(.caption)
          }.padding(10).background(Color.mint.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
        }.disabled(!model.configured || model.busy).buttonStyle(.plain)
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
      }.padding(16)
    }
    // Window-style menu extras need a preferred height; a maximum alone collapses a ScrollView.
    .frame(width: 360, height: 600).background(Color(nsColor: .controlBackgroundColor)).tint(.mint)
  }
  private func clientRow(_ group: ClientGroup) -> some View {
    VStack(spacing: 0) {
      Button {
        navigate(.integrations, client: group.client)
      } label: {
        HStack(spacing: 10) {
          ClientGlyph(client: group.client)
          Text(group.title).font(.callout.weight(.medium))
          Spacer(minLength: 4)
          Text(group.summary).font(.caption).foregroundStyle(.secondary)
          Image(systemName: "chevron.right").font(.caption2).foregroundStyle(.secondary)
        }.padding(.vertical, 10).contentShape(Rectangle())
      }.buttonStyle(.plain).help("Review \(group.title) configuration")
      Divider()
    }
  }
  private var cacheSummary: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Prompt cache").font(.caption.weight(.semibold))
      Text("Covered cache-read input share").font(.caption2).foregroundStyle(.secondary)
      if let report = model.cache.value {
        ForEach(report.clients) { client in
          VStack(alignment: .leading, spacing: 3) {
            HStack {
              Text(client.client == "codex" ? "Codex" : "Claude")
              Spacer(minLength: 4)
              Text(client.share.map { String(format: "%.0f%%", $0) } ?? "—").monospacedDigit()
            }.font(.caption)
            if let share = client.share {
              CacheShareBar(share: share)
                .accessibilityLabel("\(client.client) covered cache-read input share")
            }
            if client.status != "enabled" {
              Text(client.status.replacingOccurrences(of: "_", with: " "))
                .font(.caption2).foregroundStyle(.secondary)
            }
            if client.partial || client.observations?.coverage.incomplete == true {
              Text("Partial coverage").font(.caption2).foregroundStyle(.orange)
            }
          }
        }
      } else {
        Text("No cache report available").font(.caption).foregroundStyle(.secondary)
      }
      if let error = model.cache.error {
        InlineNotice(
          message: (model.cache.isStale ? "Stale cache report. " : "Cache unavailable. ") + error)
      }
    }
  }
  private func navigate(_ section: AppSection, client: String? = nil) {
    dismiss()
    openSection(section, client)
  }
}
