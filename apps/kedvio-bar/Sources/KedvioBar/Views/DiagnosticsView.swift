import SwiftUI

struct DiagnosticsView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 24) {
        PageHeading(
          title: "Diagnostics", subtitle: "Check the selected installation when you need to.")
        KedvioPanel {
          VStack(alignment: .leading, spacing: 18) {
            HStack {
              Label("Installation check", systemImage: "stethoscope").font(.headline)
              Spacer()
              Button(model.diagnostics == nil ? "Run diagnostics" : "Run again") {
                model.runDiagnostics()
              }
              .buttonStyle(.borderedProminent).disabled(!model.configured || model.diagnosticBusy)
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
          VStack(alignment: .leading, spacing: 12) {
            Label("Prefer the terminal?", systemImage: "terminal").font(.headline)
            Text("Open the CLI dashboard with the same selected core and state directory.")
              .font(.callout).foregroundStyle(.secondary)
            Button("Open terminal dashboard") { model.openDashboard() }.disabled(!model.configured)
            if let error = model.actionError {
              InlineNotice(message: error, symbol: "exclamationmark.circle")
            }
          }
        }
      }.padding(28).frame(maxWidth: 1040, alignment: .leading).frame(maxWidth: .infinity)
    }
  }
}
