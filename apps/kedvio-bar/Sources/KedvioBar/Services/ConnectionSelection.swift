import Foundation

/// Only the explicitly selected candidate is executed; validation never saves preferences.
struct ConnectionSelection {
  func validate(_ candidate: ConnectionCandidate, home: URL?) async throws -> ConnectionSnapshot {
    try Task.checkCancellation()
    let connection = CoreConnection(
      executable: candidate.executable, root: candidate.root, home: home)
    let inspection = try await connection.inspect()
    try Task.checkCancellation()
    return ConnectionSnapshot(candidate: candidate, inspection: inspection)
  }
}
