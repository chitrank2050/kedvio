import SwiftUI

struct DiagnosticsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      PageContent {
        Text("Check the selected installation when you need to.")
          .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
        OperationHistoryView(operations: model.visibleOperations)
        KedvioPanel {
          VStack(alignment: .leading, spacing: KedvioSpacing.content) {
            HStack {
              Label("Installation check", systemImage: "stethoscope").font(KedvioTypography.section)
              Spacer()
              Button(model.diagnostics == nil ? "Run diagnostics" : "Run again") {
                model.runDiagnostics()
              }
              .buttonStyle(KedvioPrimaryButtonStyle()).disabled(
                !model.configured || model.diagnosticBusy)
            }
            if model.diagnosticBusy {
              ProgressView("Checking your installation…")
            } else if let report = model.diagnostics {
              Text(report).font(.system(.callout, design: .monospaced)).textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
              EmptyState(
                title: "A clear picture of your setup",
                message:
                  "Inspect the selected core and tool configuration. This check is manual; it does not sign you into a client or qualify live activity.",
                symbol: "stethoscope")
            }
          }
        }
        KedvioPanel {
          VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
            Label("Prefer the terminal?", systemImage: "terminal").font(KedvioTypography.section)
            Text("Open the CLI dashboard with the same selected core and state directory.")
              .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary)
            Button("Open terminal dashboard") { model.openDashboard() }.disabled(!model.configured)
            if let error = model.actionError {
              InlineNotice(message: error, symbol: "exclamationmark.circle")
            }
          }
        }
      }
    }
  }
}
