import Foundation

struct WorkspacePackService {
  let store: ArtifactStore
  static func validate(workspace: URL, protected: [URL]) throws {
    let workspace = workspace.resolvingSymlinksInPath().standardizedFileURL.pathComponents
    for item in protected {
      let path = item.resolvingSymlinksInPath().standardizedFileURL.pathComponents
      if path.starts(with: workspace) || workspace.starts(with: path) {
        throw ArtifactError.protectedWorkspace
      }
    }
  }

  func pack(_ request: PackRequest) async throws -> StagedArtifact {
    // An estimated token budget larger than this cannot fit the artifact ceiling.
    guard request.budget > 0, request.budget <= 524288 else { throw ArtifactError.invalid }
    try Self.validate(workspace: request.workspace, protected: [request.root, store.base])
    let directory = try store.allocate()
    do {
      let file = directory.appendingPathComponent("bundle")
      _ = try await CLIProcessRunner().run(
        CLIRequest(
          executable: request.executable,
          arguments: [
            "pack", request.workspace.path, "--format", request.format.rawValue,
            "--max-tokens", String(request.budget), "--output", file.path,
          ],
          root: request.root, deadline: 60))
      try Task.checkCancellation()
      return try store.artifact(in: directory)
    } catch {
      try? store.discard(directory)
      throw error
    }
  }
}
