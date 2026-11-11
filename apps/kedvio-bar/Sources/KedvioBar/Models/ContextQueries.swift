import Foundation

struct WorkspaceResult: Decodable {
  let schema: Int
  let kind: String
  let content: String
  let estimatedTokens: UInt64?
  let warnings: [String]
}
struct LearnedRuleSnapshot: Decodable, Identifiable {
  let id: String
  let reason: String
  let ruleText: String
}
struct LearnedPreviewSnapshot: Decodable {
  let schema: Int
  let snapshotId: String
  let rules: [LearnedRuleSnapshot]
  let warnings: [String]
}
struct BenchmarkSnapshot: Decodable {
  let schema: Int
  let synthetic: Bool
  let providerRequests: Bool
  let rows: [BenchmarkRow]
  let warnings: [String]
}
struct BenchmarkRow: Decodable, Identifiable {
  var id: String { name }
  let name: String
  let samples: Int
  let p50Ms: Double?
  let p95Ms: Double?
  let unavailable: String?
}
