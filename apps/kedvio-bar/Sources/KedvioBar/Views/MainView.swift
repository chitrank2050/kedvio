import SwiftUI

/// The only standalone product window is the workspace pack editor.
struct MainView: View {
  @ObservedObject var model: AppModel
  var body: some View {
    WorkspaceView(model: model)
      .frame(minWidth: 720, minHeight: 540)
      .background(KedvioStyle.canvas)
      .foregroundStyle(KedvioStyle.ink)
      .buttonStyle(KedvioSecondaryButtonStyle())
      .tint(KedvioStyle.accent)
  }
}
