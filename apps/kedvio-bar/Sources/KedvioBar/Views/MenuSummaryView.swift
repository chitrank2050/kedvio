import SwiftUI

/// A glanceable home keeps measurements and client configuration distinct.
struct MenuSummaryView: View {
  @ObservedObject var model: AppModel
  let openSection: (AppSection, String?) -> Void
  var resumeSetup: (() -> Void)? = nil

  var body: some View {
    ScrollView {
      PageContent {
        VStack(alignment: .leading, spacing: KedvioSpacing.small) {
          ReadinessView(model: model, navigate: openSection)
          if let resumeSetup {
            Button("Resume setup", action: resumeSetup).buttonStyle(.borderless).padding(.top, 8)
          }
        }
        VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
          sectionHeading("Measurements", action: "Details", destination: .measurements)
          KedvioPanel {
            ViewThatFits(in: .horizontal) {
              HStack(alignment: .top, spacing: KedvioSpacing.medium) {
                outputSummary.frame(minWidth: 210, maxWidth: .infinity, alignment: .topLeading)
                Divider()
                cacheCard.frame(minWidth: 210, maxWidth: .infinity, alignment: .topLeading)
              }
              VStack(spacing: KedvioSpacing.medium) {
                outputSummary
                cacheCard
              }
            }
          }
          Text("Optional measurements · Integrations run independently")
            .font(KedvioTypography.detail).foregroundStyle(KedvioStyle.secondary)
        }
        if let core = model.inspection.value {
          VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
            sectionHeading("Your tools", action: "Manage", destination: .integrations)
            KedvioPanel(inset: 0) {
              VStack(spacing: 0) {
                let groups = ClientGroup.group(core.integrations)
                ForEach(groups) { group in
                  clientRow(group)
                  if group.id != groups.last?.id {
                    Divider().padding(.leading, KedvioGeometry.rowTextInset)
                  }
                }
              }
            }
          }
        }
        if let date = model.ordinary.collectedAt {
          Text("Output report read \(date.formatted(date: .abbreviated, time: .shortened))")
            .font(KedvioTypography.detail).foregroundStyle(KedvioStyle.secondary)
        }
      }
    }
  }

  private func sectionHeading(_ title: String, action: String, destination: AppSection) -> some View
  {
    HStack {
      Text(title).font(KedvioTypography.section).accessibilityAddTraits(.isHeader)
      Spacer()
      Button(action) { navigate(destination) }.buttonStyle(.borderless)
        .font(KedvioTypography.caption)
    }
  }

  private var outputSummary: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      Label("Output reduction", systemImage: "line.3.horizontal.decrease")
        .font(.system(size: 12, weight: .medium)).foregroundStyle(KedvioStyle.secondary)
      Text(
        model.ordinary.value?.estimatedTokens.map {
          $0.formatted(
            .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
              Locale(identifier: "en_US")))
        } ?? "—"
      ).font(KedvioTypography.metric).monospacedDigit()
      Text("estimated tokens reduced").font(KedvioTypography.detail).foregroundStyle(
        KedvioStyle.secondary)
      if let consent = model.inspection.value?.consent.ordinary {
        Text(
          consent == .enabled
            ? "Measurement on"
            : consent == .unavailable ? "Consent unavailable" : "Measurement off"
        )
        .font(KedvioTypography.detail).foregroundStyle(KedvioStyle.secondary)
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
    }.frame(maxWidth: .infinity, alignment: .topLeading)
  }

  private var cacheCard: some View {
    cacheSummary.frame(maxWidth: .infinity, alignment: .topLeading)
  }

  private func clientRow(_ group: ClientGroup) -> some View {
    Button {
      navigate(.integrations, client: group.client)
    } label: {
      HStack(spacing: KedvioSpacing.medium) {
        ClientGlyph(client: group.client)
        Text(group.title).font(KedvioTypography.bodyEmphasis)
        Spacer(minLength: 8)
        StatusPill(
          title: group.summary,
          tone: group.needsReview || group.unavailable
            ? .warning : group.configuredCount > 0 ? .verified : .neutral)
        Image(systemName: "chevron.right").font(.system(size: 10, weight: .medium))
          .foregroundStyle(KedvioStyle.secondary)
      }.padding(.horizontal, KedvioSpacing.content).padding(.vertical, KedvioSpacing.medium)
        .contentShape(Rectangle())
    }.buttonStyle(KedvioRowButtonStyle()).help(
      group.summary + ". Configuration does not confirm recent execution.")
  }
  private var cacheSummary: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.small) {
      Label("Prompt cache", systemImage: "arrow.triangle.2.circlepath")
        .font(.system(size: 12, weight: .medium)).foregroundStyle(KedvioStyle.secondary).help(
          "Covered cache-read input share; not remaining quota or request hit rate")

      if let report = model.cache.value {
        ForEach(report.clients) { client in
          VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
            HStack {
              Text(client.client == "codex" ? "Codex" : "Claude")
              Spacer(minLength: 4)
              Text(client.share.map { String(format: "%.0f%%", $0) } ?? "—").monospacedDigit()
            }.font(KedvioTypography.caption)
            if let share = client.share {
              CacheShareBar(share: share)
                .accessibilityLabel("\(client.client) covered cache-read input share")
            }
            if client.status != "enabled" {
              Text(client.status.replacingOccurrences(of: "_", with: " ").capitalized)
                .font(KedvioTypography.detail).foregroundStyle(KedvioStyle.secondary)
            }
            if client.partial || client.observations?.coverage.incomplete == true {
              Text("Partial coverage").font(KedvioTypography.detail).foregroundStyle(.orange)
            }
          }
        }
      } else {
        Text("No cache report available").font(KedvioTypography.caption).foregroundStyle(
          KedvioStyle.secondary)
      }
      if let error = model.cache.error {
        InlineNotice(
          message: (model.cache.isStale ? "Stale cache report. " : "Cache unavailable. ") + error)
      }
    }
  }
  private func navigate(_ section: AppSection, client: String? = nil) {
    openSection(section, client)
  }
}
