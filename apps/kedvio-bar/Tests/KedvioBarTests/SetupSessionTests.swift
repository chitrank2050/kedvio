import AppKit
import Foundation

struct SetupSessionTests {
  @MainActor static func run() {
    checkEqual(AppSection.allCases.filter(\.requiresWindow), [.pack])
    var setup = SetupSession()
    setup.client = "codex"
    setup.step = .capabilities
    setup.selectedCapabilities = ["optimizer"]
    setup.beginReview(capability: "optimizer", id: "current-review", action: .enableOptimizer)
    setup.receiveOperation(id: "old-review", status: "completed")
    checkEqual(setup.step, .review)
    setup.receiveOperation(id: "current-review", status: "partial")
    checkEqual(setup.step, .result)
    checkTrue(setup.completedCapabilities.isEmpty)
    setup.continueSelection()
    setup.beginReview(capability: "optimizer", id: "retry-review", action: .enableOptimizer)
    setup.receiveOperation(id: "retry-review", status: "completed")
    checkEqual(setup.step, .result)
    setup.restartIfCompleted(connected: true)
    checkEqual(setup.step, .client)
    checkNil(setup.client)
    checkNil(setup.reviewID)
    setup.step = .result
    setup.invalidateReview()
    checkEqual(setup.step, .capabilities)
    checkNil(setup.reviewID)
    let navigation = AppNavigation()
    checkTrue(!navigation.request(.pack, reviewActive: true))
    checkEqual(navigation.section, .overview)
    checkTrue(!navigation.request(.integrations, client: "codex", reviewActive: true))
    navigation.resolveReview()
    checkEqual(navigation.section, .integrations)
    checkEqual(navigation.client, "codex")
    checkTrue(!navigation.resolveReview())
    checkTrue(navigation.request(.pack, reviewActive: false))
    checkEqual(navigation.section, .pack)
    checkNil(navigation.client)
    let original = NSApplication.shared.appearance
    defer { NSApplication.shared.appearance = original }
    AppearancePreference.dark.apply()
    checkEqual(NSApplication.shared.appearance?.name, .darkAqua)
    AppearancePreference.light.apply()
    checkEqual(NSApplication.shared.appearance?.name, .aqua)
    AppearancePreference.system.apply()
    checkNil(NSApplication.shared.appearance)
  }
}
