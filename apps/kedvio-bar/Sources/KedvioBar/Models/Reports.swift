import Foundation

enum ReportError: Error { case incompatible }

struct OrdinaryReport: Decodable {
  let ledgerStatus: String
  let eventCount: UInt64
  let estimatedTokens: UInt64?
  let estimatedUSD: Decimal?
  let costPerMillion: Decimal?
  let measuredInput: UInt64?
  let measuredOutput: UInt64?

  enum CodingKeys: String, CodingKey {
    case ledgerStatus = "ledger_status"
    case eventCount = "event_count"
    case estimatedTokens = "estimated_tokens_saved"
    case estimatedUSD = "estimated_usd_saved"
    case costPerMillion = "cost_per_million"
    case measuredInput = "measured_input_tokens"
    case measuredOutput = "measured_output_tokens"
  }
}

struct CacheReport: Decodable {
  let schema: Int
  let metric: String
  let clients: [CacheClient]
}

struct CacheClient: Decodable, Identifiable {
  var id: String { client }
  let client: String
  let status: String
  let refreshStatus: String
  let observations: Observations?
  let share: Double?
  let partial: Bool
  enum CodingKeys: String, CodingKey {
    case client, status, observations
    case refreshStatus = "refresh_status"
    case share = "cache_read_share_percent"
    case partial = "partial_denominator"
  }
}

struct Observations: Decodable {
  let schema: Int
  let enabled: Bool
  let counts: Counts
  let accepted: UInt64
  let coveredInput: UInt64
  let coveredRead: UInt64
  let refreshedAt: String?
  let coverage: Coverage
  enum CodingKeys: String, CodingKey {
    case schema, enabled, counts, accepted, coverage
    case coveredInput = "covered_input"
    case coveredRead = "covered_read"
    case refreshedAt = "refreshed_at"
  }
}

struct Counts: Decodable {
  let input: UInt64?
  let read: UInt64?
  let write: UInt64?
  let output: UInt64?
}

struct Coverage: Decodable {
  let rejected: UInt64
  let unsupported: UInt64
  let oversized: UInt64
  let partial: UInt64
  let uncertain: UInt64
  let skipped: UInt64
  let backlog: UInt64
  var incomplete: Bool {
    [rejected, unsupported, oversized, partial, uncertain, skipped, backlog].contains { $0 > 0 }
  }
}

enum ReportDecoder {
  static func ordinary(_ data: Data) throws -> OrdinaryReport {
    let result = try JSONDecoder().decode(OrdinaryReport.self, from: data)
    guard
      ["missing", "empty", "available", "corrupt", "incompatible", "unavailable"].contains(
        result.ledgerStatus),
      result.estimatedUSD == nil || result.costPerMillion != nil
    else {
      throw ReportError.incompatible
    }
    return result
  }

  static func cache(_ data: Data) throws -> CacheReport {
    let result = try JSONDecoder().decode(CacheReport.self, from: data)
    guard result.schema == 1, result.metric == "covered_cache_read_input_token_share",
      Set(result.clients.map(\.client)) == Set(["codex", "claude"]), result.clients.count == 2
    else {
      throw ReportError.incompatible
    }
    for client in result.clients {
      guard ["enabled", "disabled", "not_enabled", "unavailable"].contains(client.status),
        client.refreshStatus == "not_requested",
        client.share.map({ $0.isFinite && (0...100).contains($0) }) ?? true
      else { throw ReportError.incompatible }
      if let observation = client.observations {
        guard observation.schema == 1, observation.coveredRead <= observation.coveredInput else {
          throw ReportError.incompatible
        }
      } else if client.status != "unavailable" {
        throw ReportError.incompatible
      }
    }
    return result
  }
}
