import Foundation

/// A read-only connection to the explicitly selected core and state root.
struct CoreConnection {
  let executable: URL
  let root: URL
  var home: URL? = nil

  func inspect() async throws -> CoreInspection {
    try validateLocation()
    var request = CLIRequest(executable: executable, arguments: ["inspect", "--json"], root: root)
    request.home = home
    let result = try await CLIProcessRunner().run(request)
    let inspection = try CoreDecoder.inspection(result.stdout)
    try validate(inspection)
    return inspection
  }

  func validate(_ inspection: CoreInspection) throws {
    func canonical(_ path: URL) -> String {
      path.standardizedFileURL.resolvingSymlinksInPath().path
    }
    try validateLocation()
    guard canonical(URL(fileURLWithPath: inspection.executable)) == canonical(executable),
      canonical(URL(fileURLWithPath: inspection.root)) == canonical(root)
    else { throw ManagementError.mismatchedContext }
  }

  private func validateLocation() throws {
    guard
      [executable, root].allSatisfy({ selected in
        [selected.standardizedFileURL, selected.resolvingSymlinksInPath()].allSatisfy { path in
          !path.pathComponents.contains {
            $0.lowercased().hasSuffix(".app") || $0.lowercased() == "staging"
          }
        }
      })
    else { throw ManagementError.incompatible }
  }
}
