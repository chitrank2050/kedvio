import SwiftUI

struct ClientExecutablePicker: View {
  let client: String
  @ObservedObject var tools: ToolsCoordinator
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      Text("Client CLI prerequisite").font(KedvioTypography.section)
      TextField(
        "Absolute \(client) executable",
        text: Binding(
          get: { tools.clientExecutables[client] ?? "" },
          set: { tools.clientExecutables[client] = $0 })
      ).textFieldStyle(.roundedBorder)
      Button("Choose \(client) CLI…") {
        let panel = NSOpenPanel()
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.message =
          "Choose the trusted native client executable. It runs only after a separate review."
        if panel.runModal() == .OK, let url = panel.url {
          tools.clientExecutables[client] = url.path
        }
      }
      Text(
        "The core fingerprints this entrypoint before requesting native plugin-store changes. No provider session or conversation is opened."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
    }
  }
}
