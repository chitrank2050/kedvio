import Foundation

/// A proposed connection is separate from the currently trusted installation.
struct ConnectionCandidate: Equatable {
  let executable: URL
  let root: URL

  init(executable: URL, root: URL) {
    self.executable = executable
    self.root = root
  }

  init(executablePath: String, rootPath: String) throws {
    guard [executablePath, rootPath].allSatisfy({ $0.hasPrefix("/") && !$0.utf8.contains(0) })
    else { throw ConnectionSelectionError.invalidPath }
    self.init(
      executable: URL(fileURLWithPath: executablePath), root: URL(fileURLWithPath: rootPath))
  }
}

struct ConnectionSnapshot {
  let candidate: ConnectionCandidate
  let inspection: CoreInspection
}

enum ConnectionSelectionError: Error, LocalizedError {
  case invalidPath
  var errorDescription: String? { "Choose absolute executable and state-directory paths." }
}

/// A terminal's private environment cannot be inferred from an executable's location.
enum ConnectionRoot {
  static func resolve(saved: String?, environment: [String: String], home: URL) throws -> URL {
    let configured = saved ?? environment["KEDVIO_ROOT"].flatMap { $0.isEmpty ? nil : $0 }
    if let configured {
      guard configured.hasPrefix("/"), !configured.utf8.contains(0) else {
        throw ConnectionSelectionError.invalidPath
      }
      return URL(fileURLWithPath: configured).standardizedFileURL
    }
    return home.appendingPathComponent("Library/Application Support/Kedvio")
  }
}
