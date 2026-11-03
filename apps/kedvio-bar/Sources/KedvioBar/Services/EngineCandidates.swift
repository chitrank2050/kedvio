import Foundation

/// Known locations are listed from metadata only; no PATH discovery or candidate execution.
enum EngineCandidates {
  static func discover(root: URL, home: URL) -> [URL] {
    let candidates = [
      root.appendingPathComponent("bin/kedvio"), home.appendingPathComponent(".cargo/bin/kedvio"),
      home.appendingPathComponent(".local/bin/kedvio"),
      URL(fileURLWithPath: "/opt/homebrew/bin/kedvio"),
      URL(fileURLWithPath: "/usr/local/bin/kedvio"),
    ]
    var paths = Set<String>()
    return candidates.filter {
      FileManager.default.isExecutableFile(atPath: $0.path)
        && paths.insert($0.resolvingSymlinksInPath().path).inserted
    }
  }
}
