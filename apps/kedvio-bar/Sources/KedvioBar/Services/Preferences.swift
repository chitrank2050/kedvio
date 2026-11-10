import AppKit
import Foundation

/// App-local appearance preference; never changes macOS system appearance.
enum AppearancePreference: String {
  case system, light, dark
  @MainActor func apply() {
    switch self {
    case .system: NSApplication.shared.appearance = nil
    case .light: NSApplication.shared.appearance = NSAppearance(named: .aqua)
    case .dark: NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
    }
  }
}

struct Preferences {
  private let defaults: UserDefaults
  init(defaults: UserDefaults = .standard) { self.defaults = defaults }
  var executable: String {
    get { defaults.string(forKey: "selectedExecutable") ?? "" }
    nonmutating set { defaults.set(newValue, forKey: "selectedExecutable") }
  }
  var root: String {
    get {
      let saved = defaults.string(forKey: "selectedRoot")
      let environment = ProcessInfo.processInfo.environment
      return
        (try? ConnectionRoot.resolve(
          saved: saved, environment: environment,
          home: FileManager.default.homeDirectoryForCurrentUser
        ))?.path ?? saved ?? environment["KEDVIO_ROOT"] ?? ""
    }
    nonmutating set { defaults.set(newValue, forKey: "selectedRoot") }
  }
  var welcomeCompleted: Bool {
    get { defaults.bool(forKey: "welcomeCompleted") }
    nonmutating set { defaults.set(newValue, forKey: "welcomeCompleted") }
  }
  var automaticRefresh: Bool {
    get { defaults.bool(forKey: "automaticRefresh") }
    nonmutating set { defaults.set(newValue, forKey: "automaticRefresh") }
  }
  var appearancePreference: AppearancePreference {
    get {
      AppearancePreference(rawValue: defaults.string(forKey: "appearancePreference") ?? "system")
        ?? .system
    }
    nonmutating set { defaults.set(newValue.rawValue, forKey: "appearancePreference") }
  }
}
