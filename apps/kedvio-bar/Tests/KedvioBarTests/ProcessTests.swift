import Darwin
import Foundation

final class ProcessTests {
  private func request(_ script: String, deadline: Double = 3, limit: Int = 4096) -> CLIRequest {
    CLIRequest(
      executable: URL(fileURLWithPath: "/bin/sh"), arguments: ["-c", script],
      root: URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("synthetic-root"),
      deadline: deadline, stdoutLimit: limit, stderrLimit: limit)
  }

  func testLiteralArgumentsAndCredentialFreeEnvironment() async throws {
    setenv("KEDVIO_SYNTHETIC_SECRET", "should-not-inherit", 1)
    defer { unsetenv("KEDVIO_SYNTHETIC_SECRET") }
    var job = request("printf '%s|%s' \"$1\" \"${KEDVIO_SYNTHETIC_SECRET-unset}\"")
    job = CLIRequest(
      executable: job.executable, arguments: job.arguments + ["test", "a;$(echo injected)\n'"],
      root: job.root)
    let result = try await CLIProcessRunner().run(job)
    checkEqual(String(decoding: result.stdout, as: UTF8.self), "a;$(echo injected)\n'|unset")
  }

  func testBothPipesAreBounded() async {
    do {
      _ = try await CLIProcessRunner().run(
        request("while :; do printf 'xxxxxxxxxxxxxxxx' >&2; done", limit: 1000))
      checkFailure("expected cap")
    } catch { checkEqual(error.localizedDescription, CLIError.outputLimit.localizedDescription) }
  }

  func testDeadlineAndCancellation() async {
    do {
      _ = try await CLIProcessRunner().run(request("sleep 30", deadline: 0.05))
      checkFailure("expected deadline")
    } catch { checkEqual(error.localizedDescription, CLIError.timeout.localizedDescription) }
    let task = Task { try await CLIProcessRunner().run(request("sleep 30")) }
    task.cancel()
    do {
      _ = try await task.value
      checkFailure("expected cancellation")
    } catch { checkEqual(error.localizedDescription, CLIError.cancelled.localizedDescription) }
  }

  func testDescendantPipeDoesNotHangAfterLeaderExit() async throws {
    let result = try await CLIProcessRunner().run(request("sleep 30 & printf done"))
    checkEqual(String(decoding: result.stdout, as: UTF8.self), "done")
  }

  func testNonzeroAndInvalidExecutable() async {
    do {
      _ = try await CLIProcessRunner().run(request("exit 7"))
      checkFailure("expected nonzero")
    } catch CLIError.exit(let code) { checkEqual(code, 7) } catch {
      checkFailure("Expected decoded CLI exit code: \(error)")
    }
    do {
      _ = try await CLIProcessRunner().run(
        CLIRequest(
          executable: URL(fileURLWithPath: "/missing-kedvio"), arguments: [],
          root: URL(fileURLWithPath: "/private/tmp")))
      checkFailure("expected missing executable")
    } catch {}
  }
}
