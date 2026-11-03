import SwiftUI

struct OperationHistoryView: View {
  let operations: [ManagementOperation]
  var body: some View {
    if !operations.isEmpty {
      KedvioPanel {
        VStack(alignment: .leading, spacing: 16) {
          Text("Recent changes").font(.headline)
          ForEach(operations, id: \.id) { operation in
            DisclosureGroup {
              VStack(alignment: .leading, spacing: 8) {
                Text("Operation \(operation.id)").font(.caption.monospaced()).textSelection(
                  .enabled)
                Text(
                  operation.committed.isEmpty
                    ? "No committed steps recorded."
                    : "Committed steps: " + operation.committed.joined(separator: ", ")
                )
                .font(.caption).foregroundStyle(KedvioStyle.secondary).textSelection(.enabled)
                if let message = operation.message {
                  Text(message).font(.callout).textSelection(.enabled)
                }
              }.padding(.top, 8)
            } label: {
              HStack {
                Text(
                  operation.status == "running"
                    ? "In progress or interrupted" : operation.status.capitalized
                ).font(.callout.weight(.medium))
                Spacer()
                Text("\(operation.committed.count) recorded steps").font(.caption).foregroundStyle(
                  .secondary)
              }
            }
            if ["running", "partial", "failed"].contains(operation.status) {
              InlineNotice(
                message:
                  "Inspect this operation and diagnostics before retrying. Cancellation does not undo committed changes.",
                symbol: "exclamationmark.circle")
            }
          }
        }
      }
    }
  }
}
