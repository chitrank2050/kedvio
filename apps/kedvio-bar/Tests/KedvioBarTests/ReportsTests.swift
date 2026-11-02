import Foundation

final class ReportsTests {
  func testWideCountsAndNulls() throws {
    let report = try ReportDecoder.ordinary(
      Data(
        #"{"ledger_status":"available","event_count":1,"estimated_tokens_saved":null,"measured_input_tokens":18446744073709551615,"measured_output_tokens":null}"#
          .utf8))
    checkEqual(report.measuredInput, UInt64.max)
    checkNil(report.estimatedTokens)
  }

  func testUnknownAndWrongTypesFail() {
    for json in [
      #"{"ledger_status":"future","event_count":0}"#,
      #"{"ledger_status":"missing","event_count":"0"}"#, "{}",
    ] {
      checkThrows(try ReportDecoder.ordinary(Data(json.utf8)))
    }
    checkThrows(
      try ReportDecoder.cache(
        Data(#"{"schema":99,"metric":"covered_cache_read_input_token_share","clients":[]}"#.utf8)))
  }

  func testKnownZeroIsDifferentFromUnavailable() throws {
    let zero = try ReportDecoder.ordinary(
      Data(
        #"{"ledger_status":"empty","event_count":0,"estimated_tokens_saved":0,"measured_input_tokens":null,"measured_output_tokens":null}"#
          .utf8))
    checkEqual(zero.estimatedTokens, 0)
    checkNil(zero.measuredInput)
  }

  func testDecimalNegativeEstimate() throws {
    let report = try ReportDecoder.ordinary(
      Data(
        #"{"ledger_status":"available","event_count":1,"estimated_tokens_saved":18446744073709551615,"estimated_usd_saved":-0.123456,"cost_per_million":3,"measured_input_tokens":null,"measured_output_tokens":null,"extra":true}"#
          .utf8))
    checkEqual(report.estimatedUSD, Decimal(string: "-0.123456"))
    checkEqual(report.estimatedTokens, UInt64.max)
  }
}
