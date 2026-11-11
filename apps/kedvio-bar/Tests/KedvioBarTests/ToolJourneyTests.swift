import Foundation

struct ToolJourneyTests {
  @MainActor static func draftsAndStaleReply() async throws {
    let gate = ToolReplyGate()
    let tools = ToolsCoordinator(loader: { _ in await gate.wait() })
    let first = CoreConnection(
      executable: URL(fileURLWithPath: "/first/kedvio"), root: URL(fileURLWithPath: "/first/state"))
    let second = CoreConnection(
      executable: URL(fileURLWithPath: "/second/kedvio"),
      root: URL(fileURLWithPath: "/second/state"))
    tools.refresh(first)
    while gate.pending.count < 1 { await Task.yield() }
    tools.draft(for: "context7").clients.insert("codex")
    tools.refresh(second)
    while gate.pending.count < 2 { await Task.yield() }
    checkTrue(tools.draft(for: "context7").clients.isEmpty)
    gate.pending[1].resume(returning: ToolsSnapshot(tools: []))
    await tools.waitForRefresh()
    checkTrue(tools.snapshot != nil)
    tools.draft(for: "context7").clients.insert("claude")
    gate.pending[0].resume(returning: ToolsSnapshot(tools: []))
    await Task.yield()
    checkEqual(tools.draft(for: "context7").clients, ["claude"])
    tools.refresh(second)
    while gate.pending.count < 3 { await Task.yield() }
    checkTrue(tools.stale)
    checkEqual(tools.draft(for: "context7").clients, ["claude"])
    gate.pending[2].resume(returning: ToolsSnapshot(tools: []))
    await tools.waitForRefresh()
    checkTrue(!tools.stale)
  }
}

@MainActor private final class ToolReplyGate {
  var pending: [CheckedContinuation<ToolsSnapshot, Never>] = []
  func wait() async -> ToolsSnapshot {
    await withCheckedContinuation { pending.append($0) }
  }
}
