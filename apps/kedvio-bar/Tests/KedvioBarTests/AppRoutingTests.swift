import AppKit
import Foundation

struct AppRoutingTests {
  @MainActor static func run() {
    checkEqual(AppDestination.allCases.map(\.rawValue), ["Home", "Tools", "Context", "Settings"])
    let windows = TaskWindows()
    let first = windows.window(for: .pack) { NSWindow() }
    let reopened = windows.window(for: .pack) {
      checkFailure("Duplicate task window")
      return NSWindow()
    }
    checkTrue(first === reopened)
    checkTrue(first !== windows.window(for: .outline) { NSWindow() })
    let navigation = AppNavigation()
    checkEqual(navigation.route.destination, .home)
    checkTrue(navigation.request(AppRoute(destination: .tools), reviewActive: false))
    checkTrue(
      navigation.request(AppRoute(destination: .tools, task: .diagnostics), reviewActive: false))
    navigation.goBack()
    checkEqual(navigation.route, AppRoute(destination: .tools))
    checkTrue(!navigation.request(AppRoute(destination: .settings), reviewActive: true))
    checkEqual(navigation.route.destination, .tools)
    navigation.resolveReview()
    checkEqual(navigation.route.destination, .settings)
    navigation.scrollAnchors[.tools] = "codex"
    navigation.select(.overview)
    checkEqual(navigation.scrollAnchors[.tools], "codex")
    checkEqual(
      PanelGeometry.resolve(visibleWidth: 1440, visibleHeight: 900), CGSize(width: 620, height: 640)
    )
    checkEqual(
      PanelGeometry.resolve(visibleWidth: 540, visibleHeight: 480), CGSize(width: 508, height: 448))
    checkTrue(PanelGeometry.navigationUsesGrid(availableWidth: 519))
    checkTrue(!PanelGeometry.navigationUsesGrid(availableWidth: 520))
  }
}
