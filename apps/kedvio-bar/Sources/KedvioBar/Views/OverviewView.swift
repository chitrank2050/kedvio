import SwiftUI

struct OverviewView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      if ResultPresentation.showsEmptyState(
        ordinary: model.ordinary.value, cache: model.cache.value),
        model.ordinary.error == nil, model.cache.error == nil
      {
        HStack(alignment: .center, spacing: KedvioSpacing.content) {
          Image(systemName: "chart.bar.xaxis").font(.system(size: 16)).foregroundStyle(
            KedvioStyle.accent
          )
          .accessibilityHidden(true)
          .accessibilityHidden(true)
          VStack(alignment: .leading, spacing: KedvioSpacing.small) {
            Text(
              model.inspection.value?.consent.ordinary == .enabled
                ? "No readings yet" : "Measurements are optional"
            ).font(KedvioTypography.section)
            Text(
              model.inspection.value?.consent.ordinary == .enabled
                ? "Results appear after measured output. Configured tools work independently."
                : "Measurement is optional. Configured tools still work."
            )
            .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
          }
        }.padding(KedvioSpacing.content).frame(maxWidth: .infinity, alignment: .leading)
          .background { ReadingSurface() }
      } else {
        KedvioPanel(inset: 16) {
          ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: KedvioSpacing.page) {
              outputCard.frame(minWidth: 300, maxWidth: .infinity, alignment: .topLeading)
              Divider()
              cacheCard.frame(minWidth: 300, maxWidth: .infinity, alignment: .topLeading)
            }.fixedSize(horizontal: false, vertical: true)
            VStack(alignment: .leading, spacing: KedvioSpacing.page) {
              outputCard
              Divider()
              cacheCard
            }
          }
        }
      }
    }
  }
  private var outputCard: some View {
    Group {
      VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
        Text("Output reduction").font(.system(size: 14, weight: .semibold))
        VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
          Text(
            model.ordinary.value?.estimatedTokens.map {
              $0.formatted(
                .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
                  Locale(identifier: "en_US")))
            } ?? "—"
          )
          .font(KedvioTypography.metric).monospacedDigit()
          Text("estimated tokens reduced").font(KedvioTypography.body).foregroundStyle(
            KedvioStyle.secondary)
        }
        if let report = model.ordinary.value {
          HStack(spacing: KedvioSpacing.small) {
            Text("\(report.eventCount.formatted()) recorded events")
            if let state = model.inspection.value?.consent.ordinary {
              Text("·")
              Text(
                state == .enabled
                  ? "Measurement on"
                  : state == .unavailable ? "Consent unavailable" : "Measurement off")
            }
          }.font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
          DisclosureGroup("How this is calculated") {
            VStack(alignment: .leading, spacing: KedvioSpacing.small) {
              Text(
                "Input: \(count(report.measuredInput)) · Output: \(count(report.measuredOutput))")
              Text("Ledger: \(report.ledgerStatus.replacingOccurrences(of: "_", with: " "))")
              if let dollars = report.estimatedUSD {
                Text("CLI cost estimate: \(NSDecimalNumber(decimal: dollars).stringValue) USD")
                if let rate = report.costPerMillion {
                  Text(
                    "Assumes \(NSDecimalNumber(decimal: rate).stringValue) USD per million estimated tokens."
                  )
                }
              }
              Text(
                "Recorded output reduction is an estimate, not provider billing or remaining context capacity."
              )
            }.font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary).padding(.top, 8)
              .textSelection(
                .enabled)
          }.font(KedvioTypography.body)
        } else {
          Text(
            "A report will appear here after the selected core can provide one. Missing data is not zero."
          )
          .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        }
        freshness(model.ordinary)
      }
    }
  }
  private var cacheCard: some View {
    Group {
      VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
        Text("Prompt cache observations").font(.system(size: 14, weight: .semibold))
        Text("Covered cache-read input share").font(KedvioTypography.body).foregroundStyle(
          KedvioStyle.secondary)
        if let report = model.cache.value {
          ForEach(report.clients) { client in
            VStack(alignment: .leading, spacing: KedvioSpacing.small) {
              HStack {
                Text(client.client == "codex" ? "Codex" : "Claude Code").font(
                  .callout.weight(.medium))
                Spacer()
                Text(client.share.map { String(format: "%.1f%%", $0) } ?? "—")
                  .font(.system(size: 14, weight: .semibold)).monospacedDigit()
              }
              if let share = client.share {
                CacheShareBar(share: share)
                  .accessibilityLabel("\(client.client) covered cache-read input share")
              }
              if client.status != "enabled" {
                Text(client.status.replacingOccurrences(of: "_", with: " ").capitalized)
                  .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
              }
              if client.partial || client.observations?.coverage.incomplete == true {
                StatusPill(title: "Partial coverage", tone: .warning)
              }
            }
          }
          DisclosureGroup("Coverage details") {
            VStack(alignment: .leading, spacing: KedvioSpacing.small) {
              if let read = model.cache.collectedAt {
                Text("Cache report read \(read.formatted(date: .abbreviated, time: .shortened))")
              }
              ForEach(report.clients) { client in
                if let observation = client.observations {
                  Text(
                    "\(client.client.capitalized): input \(count(observation.counts.input)) · read \(count(observation.counts.read)) · write \(count(observation.counts.write)) · output \(count(observation.counts.output))"
                  )
                  Text("Collected: \(observation.refreshedAt ?? "not yet")")
                }
              }
              Text(
                "This is not a request hit rate, live KV-memory meter or remaining quota. Opening the app enables no collection."
              )
            }.font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary).padding(.top, 8)
              .textSelection(
                .enabled)
          }.font(KedvioTypography.body)
        } else {
          Text(
            "No cache report available. Collection is optional and controlled separately for each source."
          )
          .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        }
        freshness(model.cache)
      }
    }
  }
  private func count(_ value: UInt64?) -> String { value.map { $0.formatted() } ?? "unknown" }
  @ViewBuilder private func freshness<T>(_ outcome: ReportOutcome<T>) -> some View {
    if let error = outcome.error {
      InlineNotice(
        message: (outcome.isStale ? "Stale report. " : "Report unavailable. ") + error,
        symbol: "exclamationmark.circle")
      if let read = outcome.collectedAt {
        Text("Last successful read \(read.formatted(date: .abbreviated, time: .shortened))")
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      }

    }

  }
}
