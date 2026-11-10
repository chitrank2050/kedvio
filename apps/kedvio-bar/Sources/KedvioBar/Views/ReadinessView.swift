import SwiftUI

/// Configuration readiness is independent of report availability and measurement consent.
struct ReadinessView: View {
  @ObservedObject var model: AppModel
  var compact = false
  let navigate: (AppSection, String?) -> Void
  private var groups: [ClientGroup] {
    ClientGroup.group(model.inspection.value?.integrations ?? [])
  }
  private var destination: AppSection? {
    if model.managementBusy { return nil }
    if model.inspection.value == nil { return .settings }
    if model.managementOperation?.status == "partial" { return .diagnostics }
    if model.inspection.isStale { return .integrations }
    if groups.contains(where: { $0.needsReview || $0.unavailable }) {
      return .integrations
    }
    if !groups.contains(where: { $0.configuredCount > 0 }) { return .integrations }
    return nil
  }
  private var client: String? {
    groups.first(where: { $0.needsReview || $0.unavailable })?.client
      ?? groups.first(where: { $0.configuredCount == 0 })?.client
  }
  private var title: String {
    if model.managementBusy { return "Review or operation in progress" }
    if model.inspection.value == nil { return "Connect Kedvio" }
    if model.managementOperation?.status == "partial" { return "A change needs inspection" }
    if model.inspection.isStale { return "Configuration needs a refresh" }
    if groups.contains(where: { $0.needsReview || $0.unavailable }) {
      return "An integration needs attention"
    }
    if groups.contains(where: { $0.configuredCount > 0 }) {
      return "Your integrations are configured"
    }
    return "Choose your first integration"
  }
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.small) {
      Text(title).font(.system(size: compact ? 19 : 22, weight: .semibold))
        .accessibilityAddTraits(.isHeader)
      Text(
        model.inspection.value == nil
          ? "Review a local CLI installation or select a trusted command."
          : "Configuration verifies setup. Observed activity and measurement are separate."
      )
      .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
      .fixedSize(horizontal: false, vertical: true)
      if let target = destination {
        Button(
          target == .settings
            ? "Review connection…"
            : target == .diagnostics ? "Inspect recovery…" : "Review integrations…"
        ) {
          navigate(target, client)
        }.buttonStyle(KedvioPrimaryButtonStyle())
      }
    }.frame(maxWidth: .infinity, alignment: .leading)
  }
}
