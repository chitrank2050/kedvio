import CryptoKit
import Foundation

struct PackagedEngine: Sendable {
  let executable: URL
  let sha256: String
  let version: String

  static func load(bundle: Bundle = .main) -> PackagedEngine? {
    struct Manifest: Decodable {
      let schema: Int
      let sha256: String
      let coreVersion: String
    }
    let manifest = bundle.bundleURL.appendingPathComponent("Contents/Resources/engine.json")
    let executable = bundle.bundleURL.appendingPathComponent("Contents/Helpers/kedvio")
    guard let metadata = try? manifest.resourceValues(forKeys: [.fileSizeKey, .isSymbolicLinkKey]),
      metadata.isSymbolicLink == false, let size = metadata.fileSize, size <= 4096,
      let reader = try? FileHandle(forReadingFrom: manifest),
      let data = try? reader.read(upToCount: 4097), data.count <= 4096,
      FileManager.default.isExecutableFile(atPath: executable.path)
    else { return nil }
    defer { try? reader.close() }
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    guard let value = try? decoder.decode(Manifest.self, from: data), value.schema == 1,
      value.sha256.utf8.count == 64,
      value.sha256.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
      !value.coreVersion.isEmpty, digest(executable) == value.sha256
    else { return nil }
    return PackagedEngine(executable: executable, sha256: value.sha256, version: value.coreVersion)
  }
  func verifiedExecutable() throws -> URL {
    guard Self.digest(executable) == sha256 else { throw ManagementError.incompatible }
    return executable
  }

  private static func digest(_ url: URL) -> String? {
    guard let metadata = try? url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey]),
      metadata.isRegularFile == true, metadata.isSymbolicLink == false,
      let reader = try? FileHandle(forReadingFrom: url)
    else { return nil }
    defer { try? reader.close() }
    var hash = SHA256()
    var total = 0
    do {
      while let data = try reader.read(upToCount: 32768), !data.isEmpty {
        total += data.count
        guard total <= 256 * 1024 * 1024 else { return nil }
        hash.update(data: data)
      }
    } catch { return nil }
    return hash.finalize().map { String(format: "%02x", $0) }.joined()
  }

}
