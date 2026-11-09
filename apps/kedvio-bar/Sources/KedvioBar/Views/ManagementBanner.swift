import SwiftUI

struct ManagementBanner: View {
  @ObservedObject var model: AppModel
  var body: some View {
    HStack(alignment: .top, spacing: KedvioSpacing.medium) {
      if model.managementBusy {
        ProgressView().controlSize(.small).padding(.top, 3)
      } else {
        Image(
          systemName: model.managementOperation?.status == "completed"
            ? "checkmark.circle" : "info.circle"
        ).foregroundStyle(KedvioStyle.secondary).padding(.top, 3)
      }
      VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
        Text(
          model.managementBusy
            ? (model.managementCanCancel ? "Applying changes" : "Preparing review")
            : "Operation result"
        ).font(KedvioTypography.section)
        if let status = model.managementStatus {
          Text(status).font(KedvioTypography.caption).lineLimit(3).textSelection(.enabled).help(
            status)
        }
      }.frame(maxWidth: .infinity, alignment: .leading)
      if model.managementBusy && model.managementCanCancel {
        Button("Request cancellation") { Task { await model.cancelManagement() } }
      } else if !model.managementBusy {
        Button {
          model.managementStatus = nil
        } label: {
          Image(systemName: "xmark")
        }
        .buttonStyle(.plain).accessibilityLabel("Dismiss operation result")
      }
    }.padding(KedvioSpacing.content).background {
      KedvioStyle.surface
    }.overlay(alignment: .top) { Divider() }
  }
}
