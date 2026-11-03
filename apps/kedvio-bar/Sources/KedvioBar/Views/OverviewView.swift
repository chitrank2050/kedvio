import SwiftUI

struct OverviewView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      ViewThatFits(in: .horizontal) {
        HStack(alignment: .top, spacing: 16) {
          outputCard.frame(minWidth: 260, maxWidth: .infinity, alignment: .topLeading)
          Divider()
          cacheCard.frame(minWidth: 260, maxWidth: .infinity, alignment: .topLeading)
        }.fixedSize(horizontal: false, vertical: true)
        VStack(spacing: 16) {
          outputCard
          cacheCard
        }
      }
    }
  }
  private var outputCard: some View {
    Group {
      VStack(alignment: .leading, spacing: 12) {
        Label("Output reduction", systemImage: "line.3.horizontal.decrease").font(.headline)
        VStack(alignment: .leading, spacing: 5) {
          Text(
            model.ordinary.value?.estimatedTokens.map {
              $0.formatted(
                .number.notation(.compactName).precision(.fractionLength(0...1)).locale(
                  Locale(identifier: "en_US")))
            } ?? "—"
          )
          .font(.system(size: 42, weight: .semibold, design: .default)).monospacedDigit()
          Text("Estimated tokens reduced").font(.callout).foregroundStyle(.secondary)
        }
        if let state = model.inspection.value?.consent.ordinary {
          Text(
            state == .enabled
              ? "Recording enabled"
              : state == .unavailable ? "Consent unavailable" : "Recording not enabled"
          )
          .font(.caption).foregroundStyle(.secondary)
        }
        if let report = model.ordinary.value {
          Text("\(report.eventCount.formatted()) recorded events").font(.callout)
          DisclosureGroup("Report details") {
            VStack(alignment: .leading, spacing: 7) {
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
            }.font(.caption).foregroundStyle(.secondary).padding(.top, 8).textSelection(.enabled)
          }.font(.callout)
        } else {
          Text(
            "A report will appear here after the selected core can provide one. Missing data is not zero."
          )
          .font(.callout).foregroundStyle(.secondary)
        }
        freshness(model.ordinary)
      }
    }
  }
  private var cacheCard: some View {
    Group {
      VStack(alignment: .leading, spacing: 12) {
        Label("Prompt cache", systemImage: "square.stack.3d.up").font(.headline)
        Text("Covered cache-read input share").font(.callout).foregroundStyle(.secondary)
        if let report = model.cache.value {
          ForEach(report.clients) { client in
            VStack(alignment: .leading, spacing: 8) {
              HStack {
                Text(client.client == "codex" ? "Codex" : "Claude Code").font(
                  .callout.weight(.medium))
                Spacer()
                Text(client.share.map { String(format: "%.1f%%", $0) } ?? "—")
                  .font(.title3.weight(.semibold)).monospacedDigit()
              }
              if let share = client.share {
                CacheShareBar(share: share)
                  .accessibilityLabel("\(client.client) covered cache-read input share")
              }
              if client.status != "enabled" {
                Text(client.status.replacingOccurrences(of: "_", with: " ").capitalized)
                  .font(.caption).foregroundStyle(.secondary)
              }
              if client.partial || client.observations?.coverage.incomplete == true {
                StatusPill(title: "Partial coverage", tone: .warning)
              }
            }
          }
          DisclosureGroup("Coverage and token details") {
            VStack(alignment: .leading, spacing: 8) {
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
            }.font(.caption).foregroundStyle(.secondary).padding(.top, 8).textSelection(.enabled)
          }.font(.callout)
        } else {
          Text(
            "No cache report available. Collection is optional and controlled separately for each source."
          )
          .font(.callout).foregroundStyle(.secondary)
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
    }
    if let date = outcome.collectedAt {
      Text("Read \(date.formatted(date: .omitted, time: .shortened))").font(.caption)
        .foregroundStyle(.secondary)
    }
  }
}
