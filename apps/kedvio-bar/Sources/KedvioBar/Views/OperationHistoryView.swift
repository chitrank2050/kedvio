import SwiftUI

struct OperationHistoryView: View {
  let operations: [ManagementOperation]
  var body: some View {
    if !operations.isEmpty {
      GroupBox("Recent core operations") {
        VStack(alignment: .leading, spacing: 12) {
          ForEach(operations, id: \.id) { operation in
            VStack(alignment: .leading, spacing: 4) {
              Text(
                operation.status == "running"
                  ? "In progress or interrupted before verification" : operation.status.capitalized
              ).fontWeight(.medium)
              Text(operation.id).font(.caption.monospaced()).textSelection(.enabled)
              Text(
                operation.committed.isEmpty
                  ? "No committed steps recorded"
                  : "Recorded committed steps: " + operation.committed.joined(separator: ", ")
              )
              .font(.caption).foregroundStyle(.secondary)
              if ["running", "partial", "failed"].contains(operation.status) {
                Text(
                  "Inspect diagnostics and this operation before retrying. A new review is required; cancellation does not roll back committed changes."
                )
                .font(.caption).foregroundStyle(.orange)
              }
            }
          }
        }.frame(maxWidth: .infinity, alignment: .leading).padding(6)
      }
    }
  }
}
