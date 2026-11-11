import Foundation

private var failures = 0
func checkFailure(_ message: String, file: StaticString = #filePath, line: UInt = #line) {
  failures += 1
  print("FAIL \(file):\(line): \(message)")
}
func checkEqual<T: Equatable>(_ a: T, _ b: T, file: StaticString = #filePath, line: UInt = #line) {
  if a != b { checkFailure("Expected \(a) == \(b)", file: file, line: line) }
}
func checkNil<T>(_ value: T?, file: StaticString = #filePath, line: UInt = #line) {
  if value != nil { checkFailure("Expected nil", file: file, line: line) }
}
func checkTrue(_ value: Bool, file: StaticString = #filePath, line: UInt = #line) {
  if !value { checkFailure("Expected true", file: file, line: line) }
}
func checkLess<T: Comparable>(_ a: T, _ b: T, file: StaticString = #filePath, line: UInt = #line) {
  if a >= b { checkFailure("Expected \(a) < \(b)", file: file, line: line) }
}
func checkThrows<T>(
  _ value: @autoclosure () throws -> T, file: StaticString = #filePath, line: UInt = #line
) {
  do {
    _ = try value()
    checkFailure("Expected error", file: file, line: line)
  } catch {}
}
func checkNoThrow<T>(
  _ value: @autoclosure () throws -> T, file: StaticString = #filePath, line: UInt = #line
) {
  do { _ = try value() } catch {
    checkFailure("Unexpected error: \(error)", file: file, line: line)
  }
}

@main
struct CheckMain {
  static func run(_ name: String, _ body: () async throws -> Void) async {
    let before = failures
    do { try await body() } catch { checkFailure("\(name): unexpected error: \(error)") }
    if before == failures { print("PASS \(name)") }
  }
  static func main() async {
    InstanceLockTests.runProbeIfRequested()
    await run("setup result identity, review routing and shared appearance") {
      SetupSessionTests.run()
    }
    await run("client presentation preserves mechanisms and uncertainty") {
      PresentationTests().testClientGroupingPreservesMechanismsAndUncertainty()
    }
    await run("menu routes select destination without stale client") {
      PresentationTests().testMenuRoutesSelectDestinationAndClearClient()
      PresentationTests().testEmptyResultsKeepKnownZeroAndCacheRecords()
    }
    await run("menu has a usable intrinsic window size") {
      try await PresentationTests().testMenuFitsARealWindowInsteadOfCollapsing()
    }
    await run("welcome progress is local and replayable") {
      try await PresentationTests().testWelcomeProgressIsLocalAndReplayable()
    }
    await run("four destinations retain nested routes and constrained geometry") {
      AppRoutingTests.run()
    }
    await run("query envelope binds schema kind and selected connection") {
      try CoreQueryTests.run()
      try CoreQueryTests.toolPreview()
      SetupJourneyTests.orderedReviews()
      DeliveryReviewTests.setupConnectionAndReplacement()
      try await DeliveryReviewTests.shutdownJoinsSupersededProcesses()
      try ArtifactConcurrencyTests.concurrentStageAndExport()
      try await ContextJourneyTests.draftsInvalidateResults()
      try await ContextJourneyTests.installedPreviewAndInvalidation()
      try await ContextJourneyTests.connectionWaitsForContextExport()
      SettingsJourneyTests.independentDrafts()
      try await ToolJourneyTests.draftsAndStaleReply()
      try await SetupJourneyTests.selectedHomeAndBootstrapVerification()
      try await SetupJourneyTests.installedOrderedSetup()
      try ContextQueryTests.contracts()
      try await ContextQueryTests.timeoutAndCancellation()
      try await ContextQueryTests.installed()
      try MeasurementTests.contracts()
      try await MeasurementTests.installed()
      try await CoreQueryTests.installedTools()
    }
    let reports = ReportsTests()
    let processes = ProcessTests()
    let artifacts = ArtifactTests()
    await run("artifact caps/write failure preserve destination") {
      try artifacts.testArtifactCapsAndWriteFailurePreserveExistingFile()
    }
    await run("export excludes owned staging and aliases") {
      try artifacts.testExportCannotBeDeletedWithStaging()
    }
    await run("wide counts/nulls") { try reports.testWideCountsAndNulls() }
    await run("unknown schemas/types") { reports.testUnknownAndWrongTypesFail() }
    await run("known zero") { try reports.testKnownZeroIsDifferentFromUnavailable() }
    await run("signed decimal") { try reports.testDecimalNegativeEstimate() }
    await run("literal args/environment") {
      try await processes.testLiteralArgumentsAndCredentialFreeEnvironment()
    }
    await run("pipe cap") { await processes.testBothPipesAreBounded() }
    await run("deadline/cancellation") { await processes.testDeadlineAndCancellation() }
    await run("descendant cleanup") {
      try await processes.testDescendantPipeDoesNotHangAfterLeaderExit()
    }
    await run("nonzero/missing executable") { await processes.testNonzeroAndInvalidExecutable() }
    await run("atomic export/foreign cleanup") {
      try artifacts.testAtomicExportAndForeignCleanupProtection()
    }
    await run("symlink/missing preservation") {
      try artifacts.testExportRejectsSymlinkAndMissingArtifactPreservesDestination()
    }
    await run("partial preview/full artifact") {
      try artifacts.testPreviewIsBoundedButExportIsComplete()
    }
    await run("protected workspace") { try artifacts.testWorkspaceCannotContainState() }
    await run("recognized crash cleanup/instance lock") {
      try artifacts.testCrashCleanupOnlyRecognizedEntries()
    }
    await run("export commit cancellation boundary") {
      try artifacts.testCancellationBeforeCommitPreservesDestination()
    }
    let integration = IntegrationTests()
    await run("cache contract/stale retention") {
      try integration.testCacheContractAndStaleRetention()
    }
    await run("fresh CLI packing/reports") {
      try await integration.testFreshCLIPackFormatsAndFailure()
    }
    await run("obsolete generations/queued wake refresh") {
      try await LifecycleTests().testObsoleteResultsAndQueuedWakeRefresh()
    }
    await run("pack settings invalidate synchronously") {
      try await LifecycleTests().testPackSettingsInvalidateWithoutViewCallbacks()
    }
    await run("failed CLI switch preserves validated connection") {
      try await ConnectionSelectionTests().testInvalidSwitchPreservesConnection()
    }
    await run("connection root precedence and racing selection") {
      try ConnectionSelectionTests().testRootPrecedence()
      try await ConnectionSelectionTests().testUnsafeLocationIsRejectedBeforeExecution()
      try await ConnectionSelectionTests().testConcurrentSwitchDiscardsOlderReply()
      try await ConnectionSelectionTests().testBusySwitchIsDeferred()
      try await ConnectionSelectionTests().testShutdownCancelsConnectionInspection()
    }
    await run("release selections reject incompatible or unavailable data") {
      try CoreReleaseTests().testReleaseSelectionIsBoundedAndRootBound()
      try await CoreReleaseTests().testChangedBootstrapIsNotExecuted()
    }
    await run("core inspection schemas/independent state") {
      try ManagementTests().testInspectionStatesAndSchemas()
    }
    await run("inspection binds selected engine and root") {
      try ManagementTests().testConnectionRejectsDifferentEngineAndRoot()
      try ManagementTests().testConnectionRejectsBundledSeedAndAlias()
      try ManagementTests().testConnectionRejectsEphemeralStateRoot()
    }
    await run("management typed failure and isolated home") {
      try await processes.testManagementRetainsTypedFailureAndSyntheticHome()
    }
    await run("management commit survives deadline") {
      try await processes.testCommitFinishesAfterDeadline()
    }
    await run("native reviewed changes in synthetic home") {
      try await ManagementTests().testReviewedNativeRoundTripUsesOnlySyntheticHome()
    }
    await run("workspace-free reviewed controls preserve consent") {
      try await ManagementTests().testWorkspaceFreeControlsUseReviewedSyntheticProfile()
    }
    await run("default instance lock ignores TMPDIR home and core root") {
      try InstanceLockTests().testDefaultLockIgnoresLaunchEnvironment()
      try InstanceLockTests().testUnsafeStorageRemainsRejected()
    }
    await run("single instance lock before model startup") {
      try ManagementTests().testInstanceLockExcludesSecondLaunchAndReleases()
    }
    await run("synthetic home stays test-bundle-only") {
      try ManagementTests().testSyntheticProfileCannotRedirectDistributionHome()
    }
    await run("app-first reviewed bootstrap survives app removal") {
      try await ManagementTests().testAppFirstBootstrapConnectsDurableEngineWithoutWorkspace()
    }
    await run("quit waits for pending or committed management result") {
      try await ManagementLifecycleTests().testQuitWaitsForPendingAndCommittedOperations()
    }
    await run("existing CLI candidates are never automatically executed") {
      try ManagementTests().testExistingCandidatesAreMetadataOnly()
    }
    await run("packaged seed hash checked before execution") {
      try ManagementTests().testPackagedSeedIntegrityIsCheckedBeforeExecution()
    }
    print("Native checks: \(failures) failure(s)")
    exit(failures == 0 ? 0 : 1)
  }
}
