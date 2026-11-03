import Darwin
import Foundation

struct CLIRequest {
  let executable: URL
  let arguments: [String]
  let root: URL
  var deadline: TimeInterval = 10
  var stdoutLimit = 2 * 1024 * 1024
  var stderrLimit = 32 * 1024
  var home: URL? = nil
  var acceptNonzeroExit = false
  // A core mutation must finish its commit before a caller handles cancellation or timeout.
  var finishCommit = false
}

struct CLIResult {
  let stdout: Data
  let stderr: Data
  var exitCode: Int32 = 0
}
enum CLIError: Error, LocalizedError {
  case invalidExecutable, spawn, timeout, outputLimit
  case exit(Int32)
  case cancelled
  var errorDescription: String? {
    switch self {
    case .invalidExecutable: return "Choose an executable Kedvio binary using an absolute path."
    case .spawn: return "The selected CLI could not be started."
    case .timeout: return "The CLI exceeded this operation's time limit."
    case .outputLimit:
      return "The CLI exceeded this operation's output limit. Use the CLI directly for larger jobs."
    case .exit(let status):
      return
        "The CLI exited with status \(status). Check compatibility, permissions and the selected root."
    case .cancelled: return "Operation cancelled."
    }
  }
}

private final class Cancellation: @unchecked Sendable {
  private let lock = NSLock()
  private var value = false
  func cancel() {
    lock.lock()
    value = true
    lock.unlock()
  }
  var isCancelled: Bool {
    lock.lock()
    defer { lock.unlock() }
    return value
  }
}

struct CLIProcessRunner {
  func run(_ request: CLIRequest) async throws -> CLIResult {
    let cancellation = Cancellation()
    return try await withTaskCancellationHandler {
      try await Task.detached { try Self.execute(request, cancellation: cancellation) }.value
    } onCancel: {
      cancellation.cancel()
    }
  }

  // The unreaped group leader reserves its PID until group cleanup is complete.
  // waitid(WNOWAIT) lets us detect exit without allowing PID/group reuse.
  private static func execute(_ request: CLIRequest, cancellation: Cancellation) throws -> CLIResult
  {
    guard request.executable.path.hasPrefix("/"), request.root.path.hasPrefix("/"),
      FileManager.default.isExecutableFile(atPath: request.executable.path),
      !request.executable.path.utf8.contains(0), !request.root.path.utf8.contains(0),
      request.home.map({ $0.path.hasPrefix("/") && !$0.path.utf8.contains(0) }) ?? true,
      !request.arguments.contains(where: { $0.utf8.contains(0) })
    else { throw CLIError.invalidExecutable }
    if cancellation.isCancelled { throw CLIError.cancelled }
    let output = Pipe()
    let errors = Pipe()
    var actions: posix_spawn_file_actions_t?
    var attributes: posix_spawnattr_t?
    guard posix_spawn_file_actions_init(&actions) == 0, posix_spawnattr_init(&attributes) == 0
    else { throw CLIError.spawn }
    defer {
      posix_spawn_file_actions_destroy(&actions)
      posix_spawnattr_destroy(&attributes)
    }
    guard
      posix_spawnattr_setflags(
        &attributes, Int16(POSIX_SPAWN_SETPGROUP | POSIX_SPAWN_CLOEXEC_DEFAULT)) == 0,
      posix_spawnattr_setpgroup(&attributes, 0) == 0,
      posix_spawn_file_actions_addopen(&actions, STDIN_FILENO, "/dev/null", O_RDONLY, 0) == 0,
      posix_spawn_file_actions_adddup2(
        &actions, output.fileHandleForWriting.fileDescriptor, STDOUT_FILENO) == 0,
      posix_spawn_file_actions_adddup2(
        &actions, errors.fileHandleForWriting.fileDescriptor, STDERR_FILENO) == 0
    else { throw CLIError.spawn }
    let arguments = ([request.executable.path] + request.arguments).map { strdup($0) } + [nil]
    let home = (request.home ?? FileManager.default.homeDirectoryForCurrentUser).path
    let values: [String] = [
      "HOME=\(home)", "PATH=/usr/bin:/bin", "LANG=en_US.UTF-8", "NO_COLOR=1",
      "KEDVIO_ROOT=\(request.root.path)",
    ]
    let environment = values.map { $0.withCString { strdup($0) } } + [nil]
    defer {
      for value in arguments { free(value) }
      for value in environment { free(value) }
    }
    var pid: pid_t = 0
    let spawned = arguments.withUnsafeBufferPointer { argv in
      environment.withUnsafeBufferPointer { envp in
        posix_spawn(
          &pid, request.executable.path, &actions, &attributes, argv.baseAddress!, envp.baseAddress!
        )
      }
    }
    guard spawned == 0 else { throw CLIError.spawn }
    try? output.fileHandleForWriting.close()
    try? errors.fileHandleForWriting.close()
    let outFD = output.fileHandleForReading.fileDescriptor
    let errFD = errors.fileHandleForReading.fileDescriptor
    defer {
      try? output.fileHandleForReading.close()
      try? errors.fileHandleForReading.close()
    }
    _ = fcntl(outFD, F_SETFL, O_NONBLOCK)
    _ = fcntl(errFD, F_SETFL, O_NONBLOCK)
    var stdout = Data()
    var stderr = Data()
    var stop: CLIError?
    var stoppedAt: TimeInterval?
    let began = ProcessInfo.processInfo.systemUptime
    func drain(_ fd: Int32, into data: inout Data, limit: Int) {
      var buffer = [UInt8](repeating: 0, count: 8192)
      for _ in 0..<32 {
        let count = Darwin.read(fd, &buffer, buffer.count)
        if count <= 0 { break }
        if data.count + count > limit {
          stop = stop ?? .outputLimit
          if request.finishCommit { continue }
          break
        }
        data.append(contentsOf: buffer.prefix(count))
      }
    }
    while true {
      drain(outFD, into: &stdout, limit: request.stdoutLimit)
      drain(errFD, into: &stderr, limit: request.stderrLimit)
      let now = ProcessInfo.processInfo.systemUptime
      if cancellation.isCancelled { stop = stop ?? .cancelled }
      if now - began > request.deadline { stop = stop ?? .timeout }
      if stop != nil && !request.finishCommit {
        if stoppedAt == nil {
          stoppedAt = now
          killpg(pid, SIGTERM)
        }
        if now - (stoppedAt ?? now) >= 2 { killpg(pid, SIGKILL) }
      }
      var info = siginfo_t()
      let waited = waitid(P_PID, id_t(pid), &info, WEXITED | WNOHANG | WNOWAIT)
      if waited == 0 && info.si_pid == pid {
        killpg(pid, SIGKILL)
        var status: Int32 = 0
        while waitpid(pid, &status, 0) < 0 && errno == EINTR {}
        drain(outFD, into: &stdout, limit: request.stdoutLimit)
        drain(errFD, into: &stderr, limit: request.stderrLimit)
        if let stop { throw stop }
        let signal = status & 0x7f
        let exitCode = signal == 0 ? (status >> 8) & 0xff : 128 + signal
        guard exitCode == 0 || request.acceptNonzeroExit else { throw CLIError.exit(exitCode) }
        return CLIResult(stdout: stdout, stderr: stderr, exitCode: exitCode)
      }
      if waited < 0 && errno != EINTR { throw CLIError.spawn }
      usleep(10_000)
    }
  }
}
