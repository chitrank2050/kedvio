import Foundation

/// Synthetic acceptance is available only in explicitly isolated development bundles.
enum SyntheticProfile {
  static func home(identity: String?, arguments: [String]) -> URL? {
    guard identity?.hasPrefix("com.kedvio.companion.test.") == true,
      let flag = arguments.firstIndex(of: "--test-home"), arguments.indices.contains(flag + 1)
    else { return nil }
    let value = arguments[flag + 1]
    guard value.hasPrefix("/"), !value.utf8.contains(0) else { return nil }
    let home = URL(fileURLWithPath: value).standardizedFileURL.resolvingSymlinksInPath()
    var directory: ObjCBool = false
    guard FileManager.default.fileExists(atPath: home.path, isDirectory: &directory),
      directory.boolValue
    else { return nil }
    let temporaryRoots = [
      FileManager.default.temporaryDirectory, URL(fileURLWithPath: "/private/tmp"),
    ]
    guard
      temporaryRoots.contains(where: {
        let parent = $0.standardizedFileURL.resolvingSymlinksInPath().path
        return home.path.hasPrefix(parent.hasSuffix("/") ? parent : parent + "/")
      })
    else { return nil }
    return home
  }
}
