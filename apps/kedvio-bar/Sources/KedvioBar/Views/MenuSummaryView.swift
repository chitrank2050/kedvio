import SwiftUI

/// A glanceable home keeps measurements and client configuration distinct.
struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  let openSection: (AppSection, String?) -> Void
  var resumeSetup: (() -> Void)? = nil
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    ScrollView {
      PageContent {
        KedvioPanel {
          ReadinessView(model: model, navigate: openSection)
          if let resumeSetup {
            Button("Resume setup", action: resumeSetup).buttonStyle(.borderless).padding(.top, 8)
          }
        }
        VStack(alignment: .leading, spacing: 12) {
          sectionHeading("At a glance", action: "Details", destination: .measurements)
          ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: 12) {
              outputSummary.frame(minWidth: 240, maxWidth: .infinity, alignment: .topLeading)
              cacheCard.frame(minWidth: 240, maxWidth: .infinity, alignment: .topLeading)
            }
            VStack(spacing: 12) {
              outputSummary
              cacheCard
            }
          }
          Text("Measurements are optional. Configured integrations work independently of this app.")
            .font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
        }
        if let core = model.inspection.value {
          VStack(alignment: .leading, spacing: 12) {
            sectionHeading("Your tools", action: "Manage", destination: .integrations)
            KedvioPanel(inset: 0) {
              VStack(spacing: 0) {
                let groups = ClientGroup.group(core.integrations)
                ForEach(groups) { group in
                  clientRow(group)
                  if group.id != groups.last?.id { Divider().padding(.leading, 54) }
                }
              }
            }
          }
        }
        if let date = model.ordinary.collectedAt {
          Text("Output report read \(date.formatted(date: .abbreviated, time: .shortened))")
            .font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
        }
      }
    }
  }

  private func sectionHeading(_ title: String, action: String, destination: AppSection) -> some View
  {
    HStack {
      Text(title).font(.system(size: 13, weight: .semibold)).accessibilityAddTraits(.isHeader)
      Spacer()
      Button(action) { navigate(destination) }.buttonStyle(.borderless)
        .font(.system(size: 12))
    }
  }

  private var outputSummary: some View {
    KedvioPanel(inset: 16) {
      VStack(alignment: .leading, spacing: 10) {
        Label("Output reduction", systemImage: "line.3.horizontal.decrease")
          .font(.system(size: 12, weight: .medium)).foregroundStyle(KedvioStyle.secondary)
        Text(
          model.ordinary.value?.estimatedTokens.map {
            $0.formatted(
              .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
                Locale(identifier: "en_US")))
          } ?? "—"
        ).font(.system(size: 34, weight: .semibold)).monospacedDigit()
        Text("estimated tokens reduced").font(.system(size: 11)).foregroundStyle(
          KedvioStyle.secondary)
        if let consent = model.inspection.value?.consent.ordinary {
          Text(
            consent == .enabled
              ? "Measurement on"
              : consent == .unavailable ? "Consent unavailable" : "Measurement off"
          )
          .font(.system(size: 11)).foregroundStyle(KedvioStyle.secondary)
        }
        if let report = model.ordinary.value,
          !["missing", "empty", "available"].contains(report.ledgerStatus)
        {
          InlineNotice(
            message: "Output ledger " + report.ledgerStatus + ". Inspect measurement details.")
        }
        if let error = model.ordinary.error {
          InlineNotice(
            message: (model.ordinary.isStale ? "Stale output report. " : "Output unavailable. ")
              + error)
        }
      }.frame(maxWidth: .infinity, minHeight: 134, alignment: .topLeading)
    }
  }

  private var cacheCard: some View {
    KedvioPanel(inset: 16) {
      cacheSummary.frame(maxWidth: .infinity, minHeight: 134, alignment: .topLeading)
    }
  }

  private func clientRow(_ group: ClientGroup) -> some View {
    Button {
      navigate(.integrations, client: group.client)
    } label: {
      HStack(spacing: 12) {
        ClientGlyph(client: group.client)
        Text(group.title).font(.system(size: 13, weight: .medium))
        Spacer(minLength: 8)
        StatusPill(
          title: group.summary,
          tone: group.needsReview || group.unavailable
            ? .warning : group.configuredCount > 0 ? .verified : .neutral)
        Image(systemName: "chevron.right").font(.system(size: 10, weight: .medium))
          .foregroundStyle(KedvioStyle.secondary)
      }.padding(.horizontal, 14).padding(.vertical, 12).contentShape(Rectangle())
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
    if section.requiresWindow { dismiss() }
    openSection(section, client)
  }
}
