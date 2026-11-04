import Foundation

struct Preferences {
  private let defaults: UserDefaults
  init(defaults: UserDefaults = .standard) { self.defaults = defaults }
  var executable: String {
    get { defaults.string(forKey: "selectedExecutable") ?? "" }
    nonmutating set { defaults.set(newValue, forKey: "selectedExecutable") }
  }
  var root: String {
    get {
      defaults.string(forKey: "selectedRoot")
        ?? FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Application Support/Kedvio").path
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
}
