import Foundation

enum PackFormat: String, CaseIterable, Identifiable {
  case xml, markdown, json
  var id: String { rawValue }
  var fileExtension: String { self == .markdown ? "md" : rawValue }
}

struct PackRequest {
  let executable: URL
  let root: URL
  let workspace: URL
  let format: PackFormat
  let budget: Int
}

struct StagedArtifact {
  let directory: URL
  let file: URL
  let size: Int
  let preview: String
  var previewIsPartial: Bool { size > 64 * 1024 }
  func read() throws -> Data {
    let values = try file.resourceValues(forKeys: [
      .isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey,
    ])
    guard values.isRegularFile == true, values.isSymbolicLink != true,
      values.fileSize == size, size <= 2 * 1024 * 1024
    else { throw ArtifactError.invalid }
    return try Data(contentsOf: file)
  }
}

enum ArtifactError: Error, LocalizedError {
  case invalid, protectedWorkspace, exportFailed, exportCancelled
  var errorDescription: String? {
    switch self {
    case .invalid: return "The staged bundle is unavailable or exceeds the app's size limit."
    case .protectedWorkspace: return "Choose a workspace outside Kedvio and companion state."
    case .exportFailed: return "The bundle could not be exported. The destination was not replaced."
    case .exportCancelled: return "Export cancelled. The destination was not replaced."
    }
  }
}
