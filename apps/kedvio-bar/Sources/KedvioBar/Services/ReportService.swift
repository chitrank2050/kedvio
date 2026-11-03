import Foundation

struct ReportOutcome<Value> {
  var value: Value?
  var collectedAt: Date?
  var error: String?
  var isStale: Bool { value != nil && error != nil }
  mutating func update(_ result: Result<Value, Error>) {
    switch result {
    case .success(let value):
      self.value = value
      collectedAt = Date()
      error = nil
    case .failure(let failure):
      error =
        (failure as? CLIError)?.localizedDescription
        ?? (failure as? ManagementError)?.localizedDescription
        ?? "This report is incompatible or unavailable."
    }
  }
}

struct ReportSnapshot {
  let version: String?
  let ordinary: Result<OrdinaryReport, Error>
  let cache: Result<CacheReport, Error>
  var inspection: Result<CoreInspection, Error> = .failure(ManagementError.incompatible)
}

struct ReportService {
  let executable: URL
  let root: URL
  var home: URL? = nil
  func refresh() async -> ReportSnapshot {
    let version = try? await CLIProcessRunner().run(
      CLIRequest(
        executable: executable, arguments: ["--version"], root: root, stdoutLimit: 4096, home: home)
    )
    var ordinary: Result<OrdinaryReport, Error>
    var cache: Result<CacheReport, Error>
    do {
      let data = try await CLIProcessRunner().run(
        CLIRequest(
          executable: executable, arguments: ["savings", "--json"], root: root, home: home))
      ordinary = .success(try ReportDecoder.ordinary(data.stdout))
    } catch { ordinary = .failure(error) }
    do {
      let data = try await CLIProcessRunner().run(
        CLIRequest(
          executable: executable, arguments: ["savings", "--cache", "--json"], root: root,
          home: home))
      cache = .success(try ReportDecoder.cache(data.stdout))
    } catch { cache = .failure(error) }
    let inspection: Result<CoreInspection, Error>
    do {
      inspection = .success(
        try await CoreConnection(executable: executable, root: root, home: home).inspect())
    } catch { inspection = .failure(error) }
    return ReportSnapshot(
      version: version.map {
        String(decoding: $0.stdout, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
      }, ordinary: ordinary, cache: cache, inspection: inspection)
  }
}

struct DoctorReport: Decodable {
  struct Client: Decodable {
    let name: String
    let detected: Bool
  }
  struct Tool: Decodable {
    let name: String
    let installed: Bool
    let healthy: Bool
  }
  let clients: [Client]
  let runtimes: [Tool]
  let tools: [Tool]
  var summary: String {
    (["Detection is not authentication or native qualification."]
      + clients.map { "\($0.name): \($0.detected ? "detected" : "not detected")" }
      + (runtimes + tools).map {
        "\($0.name): \($0.healthy ? "healthy" : $0.installed ? "needs attention" : "not installed")"
      }).joined(separator: "\n")
  }
}

enum TerminalLaunch {
  // AppleScript's quoted form handles literal shell paths, including newlines.
  static let script = """
    on run argv
        set commandText to "env HOME=" & quoted form of (item 3 of argv) & " KEDVIO_ROOT=" & quoted form of (item 2 of argv) & " " & quoted form of (item 1 of argv) & " dashboard"
        tell application "Terminal"
            activate
            do script commandText
        end tell
    end run
    """
}
