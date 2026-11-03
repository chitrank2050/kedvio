import Foundation

/// Only confirmed absence earns an empty state; unknown, partial and measured-zero reports keep details.
enum ResultPresentation {
  static func showsEmptyState(ordinary: OrdinaryReport?, cache: CacheReport?) -> Bool {
    guard let ordinary, let cache,
      ["missing", "empty", "available"].contains(ordinary.ledgerStatus),
      ordinary.estimatedTokens == nil, ordinary.eventCount == 0,
      !cache.clients.isEmpty
    else { return false }
    return cache.clients.allSatisfy { client in
      guard ["enabled", "disabled", "not_enabled"].contains(client.status),
        client.share == nil, !client.partial, let observation = client.observations,
        observation.accepted == 0, observation.coveredInput == 0, observation.coveredRead == 0,
        !observation.coverage.incomplete
      else { return false }
      return [
        observation.counts.input, observation.counts.read, observation.counts.write,
        observation.counts.output,
      ].allSatisfy { $0 == nil || $0 == 0 }
    }
  }
}
