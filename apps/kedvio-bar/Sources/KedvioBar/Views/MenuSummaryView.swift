import SwiftUI

struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  let openSection: (AppSection, String?) -> Void
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    VStack(spacing: 0) {
      HStack(spacing: 10) {
        KedvioBrand(compact: true)
        Spacer()
        if model.refreshing { ProgressView().controlSize(.small) }
        Button {
          model.refresh()
        } label: {
          Image(systemName: "arrow.clockwise").font(.system(size: 13, weight: .medium)).frame(
            width: 28, height: 28)
        }.buttonStyle(.borderless).disabled(!model.configured || model.refreshing)
          .accessibilityLabel("Refresh local reports")
      }.padding(.horizontal, 18).padding(.vertical, 12).background(KedvioStyle.canvas)
      ScrollView {
        VStack(alignment: .leading, spacing: 16) {
          HStack(spacing: 6) {
            Circle().fill(
              model.inspection.value == nil || model.inspection.isStale
                ? KedvioStyle.secondary : KedvioStyle.meter
            )
            .frame(width: 5, height: 5).accessibilityHidden(true)
            Text(
              model.inspection.value == nil
                ? "Core unavailable"
                : model.inspection.isStale ? "Inspection is stale" : "Core available")
            Spacer()
            if let date = model.ordinary.collectedAt {
              Text(date.formatted(date: .omitted, time: .shortened)).help(
                "Output report read at this time")
            }
          }.font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
          results
          if let core = model.inspection.value {
            HStack {
              Text("Integrations").font(.system(size: 12, weight: .semibold))
              Spacer()
              Button("Manage") { navigate(.integrations) }.font(.system(size: 11)).buttonStyle(
                .borderless)
            }
            KedvioPanel(inset: 4) {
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
                  Menu {
                    ForEach(additional) { group in
                      Button(group.title + " · " + group.summary) {
                        navigate(.integrations, client: group.client)
                      }
                    }
                  } label: {
                    HStack {
                      Text("More clients").font(.system(size: 11))
                      Spacer()
                      Text("\(additional.count)").font(.system(size: 10)).foregroundStyle(
                        KedvioStyle.secondary)
                    }.padding(.horizontal, 10).padding(.vertical, 7)
                  }.menuStyle(.borderlessButton)
                }
              }
            }
          }
        }.padding(16)
      }
      VStack(spacing: 12) {
        Button {
          navigate(.workspace)
        } label: {
          HStack(spacing: 10) {
            Image(systemName: "folder").foregroundStyle(KedvioStyle.accent)
            Text("Pack a workspace").font(.system(size: 13, weight: .medium))
            Spacer()
            Image(systemName: "arrow.up.right").font(.system(size: 11))
          }.padding(.horizontal, 14).frame(height: 38)
            .modifier(KedvioGlass(radius: 12))
        }.buttonStyle(.plain).disabled(!model.configured || model.busy)
          .opacity(!model.configured || model.busy ? 0.4 : 1)
        HStack {
          Button {
            navigate(.dashboard)
          } label: {
            HStack(spacing: 6) {
              Image(systemName: "rectangle.inset.filled")
              Text("Dashboard")
              Text("⌘1").font(.system(size: 10)).foregroundStyle(KedvioStyle.secondary)
            }
          }.keyboardShortcut("1")
          Spacer()
          Button {
            navigate(.settings)
          } label: {
            Image(systemName: "gearshape").frame(width: 24, height: 24)
          }
          .accessibilityLabel("Settings")
          Button {
            NSApp.terminate(nil)
          } label: {
            Image(systemName: "power").frame(width: 24, height: 24)
          }
          .accessibilityLabel("Quit Kedvio")
        }.font(.system(size: 11)).buttonStyle(.borderless).foregroundStyle(KedvioStyle.secondary)
      }.padding(.horizontal, 16).padding(.top, 10).padding(.bottom, 12)
    }
    // A preferred height keeps the native menu window from collapsing around its scrolling middle.
    .frame(width: 360, height: 500).background(KedvioStyle.canvas)
    .foregroundStyle(KedvioStyle.ink).tint(KedvioStyle.accent)
  }
  @ViewBuilder private var results: some View {
    if model.inspection.value == nil {
      VStack(alignment: .leading, spacing: 10) {
        Text("Bring your tools together").font(.system(size: 17, weight: .semibold))
        Text("Install a core or choose your existing CLI.").font(.system(size: 12)).foregroundStyle(
          KedvioStyle.secondary)
        Button("Set up Kedvio…") { navigate(.settings) }.buttonStyle(KedvioPrimaryButtonStyle())
        if let error = model.inspection.error { InlineNotice(message: error) }
      }.padding(.vertical, 4)
    } else if ResultPresentation.showsEmptyState(
      ordinary: model.ordinary.value, cache: model.cache.value),
      model.ordinary.error == nil, model.cache.error == nil
    {
      VStack(alignment: .leading, spacing: 7) {
        Text("No measurements yet").font(.system(size: 17, weight: .semibold))
        Text(
          model.inspection.value?.consent.ordinary == .enabled
            ? "Results appear after measured output."
            : "Recording is optional. Your tools stay independent."
        )
        .font(.system(size: 12)).foregroundStyle(KedvioStyle.secondary)
        Button("Measurement settings") { navigate(.settings) }.font(.system(size: 12)).buttonStyle(
          .borderless)
      }.padding(.vertical, 4)
    } else {
      HStack(alignment: .top, spacing: 16) {
        VStack(alignment: .leading, spacing: 6) {
          Text("Output reduction").font(.system(size: 11, weight: .medium))
          Text(
            model.ordinary.value?.estimatedTokens.map {
              $0.formatted(
                .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
                  Locale(identifier: "en_US")))
            } ?? "—"
          ).font(.system(size: 30, weight: .semibold)).monospacedDigit()
          Text("estimated tokens").font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
          if let consent = model.inspection.value?.consent.ordinary, consent != .enabled {
            Text(consent == .unavailable ? "Consent unavailable" : "Measurement off").font(
              .system(size: 10)
            ).foregroundStyle(KedvioStyle.secondary)
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
        cacheSummary.frame(maxWidth: .infinity, alignment: .leading)
      }
      if let report = model.ordinary.value,
        !["missing", "empty", "available"].contains(report.ledgerStatus)
      {
        InlineNotice(
          message: "Output ledger " + report.ledgerStatus + ". Inspect results in Dashboard.",
          symbol: "exclamationmark.circle")
      }
      if let error = model.ordinary.error {
        InlineNotice(
          message: (model.ordinary.isStale ? "Stale output report. " : "Output unavailable. ")
            + error)
      }
    }
  }
  private func clientRow(_ group: ClientGroup) -> some View {
    Button {
      navigate(.integrations, client: group.client)
    } label: {
      HStack(spacing: 9) {
        ClientGlyph(client: group.client)
        Text(group.title).font(.system(size: 12, weight: .medium))
        Spacer(minLength: 4)
        if group.needsReview || group.unavailable {
          Image(systemName: "exclamationmark.circle.fill").foregroundStyle(KedvioStyle.warning)
            .font(.system(size: 10))
        }
        Text(
          group.configuredCount == 0 && !group.needsReview && !group.unavailable
            ? "Set up" : group.summary
        )
        .font(.system(size: 10)).foregroundStyle(KedvioStyle.secondary)
        Image(systemName: "chevron.right").font(.system(size: 9)).foregroundStyle(
          KedvioStyle.secondary)
      }.padding(.horizontal, 8).frame(minHeight: 38).contentShape(Rectangle())
    }.buttonStyle(.plain).help(group.summary + ". Configuration does not confirm recent execution.")
  }
  private var cacheSummary: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Prompt cache").font(.system(size: 11, weight: .medium)).help(
        "Covered cache-read input share; not remaining quota or request hit rate")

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
                .font(.caption2).foregroundStyle(KedvioStyle.secondary)
            }
            if client.partial || client.observations?.coverage.incomplete == true {
              Text("Partial coverage").font(.caption2).foregroundStyle(.orange)
            }
          }
        }
      } else {
        Text("No cache report available").font(.caption).foregroundStyle(KedvioStyle.secondary)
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
