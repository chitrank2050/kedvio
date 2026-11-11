import Foundation

struct SettingsJourneyTests {
  @MainActor static func independentDrafts() {
    let settings = SettingsCoordinator()
    checkEqual(settings.transcriptRefreshCalls, 0)
    checkNil(settings.enableRequest(client: "codex"))
    settings.sourceDrafts["codex"] = "/synthetic/codex"
    settings.histories["codex"] = "existing"
    checkEqual(
      settings.enableRequest(client: "codex"),
      .enable(
        client: "codex", source: URL(fileURLWithPath: "/synthetic/codex"), history: "existing"))
    checkNil(settings.enableRequest(client: "claude"))
    settings.sourceDrafts["codex"] = "relative"
    checkNil(settings.enableRequest(client: "codex"))
    settings.invalidate()
    checkEqual(settings.transcriptRefreshCalls, 0)
  }
}
