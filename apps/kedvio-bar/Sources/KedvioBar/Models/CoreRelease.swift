import Foundation

/// An expiring selection describes an official release; only a reviewed plan can install it.
struct CoreRelease: Decodable {
  let schema: Int
  let id: String
  let version: String
  let target: String
  let archiveSha256: String
  let archiveBytes: UInt64?
  let destination: String
  let expiresAt: UInt64

  static func decode(_ data: Data, root: URL, now: UInt64 = UInt64(Date().timeIntervalSince1970))
    throws -> CoreRelease
  {
    try CoreDecoder.failure(data)
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    let value = try decoder.decode(CoreRelease.self, from: data)
    guard value.schema == 1, CoreDecoder.validID(value.id), value.target == "aarch64-apple-darwin",
      value.version.range(
        of: #"^[0-9]+\.[0-9]+\.[0-9]+(?:\+[0-9A-Za-z.-]+)?$"#, options: .regularExpression) != nil,
      value.archiveSha256.utf8.count == 64,
      value.archiveSha256.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
      value.archiveBytes.map({ $0 > 0 && $0 <= 100 * 1024 * 1024 }) ?? true,
      value.expiresAt > now, value.expiresAt - now <= 900,
      value.destination.hasPrefix("/"),
      URL(fileURLWithPath: value.destination).standardizedFileURL.resolvingSymlinksInPath()
        == root.appendingPathComponent("bin/kedvio").standardizedFileURL.resolvingSymlinksInPath()
    else { throw ManagementError.incompatible }
    return value
  }
}
