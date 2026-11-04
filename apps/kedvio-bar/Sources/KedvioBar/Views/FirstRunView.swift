import SwiftUI

/// A local, skippable introduction; all installation and configuration stays in reviewed core flows.
struct FirstRunView: View {
  @ObservedObject var model: AppModel
  let openSection: (AppSection, String?) -> Void
  @StateObject private var progress = FirstRunProgress()
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  private let steps = ["Welcome", "Your core", "Your tools", "Ready"]
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        KedvioBrand(compact: true)
        Spacer()
        Button("Skip setup") { finish(.dashboard) }.buttonStyle(.borderless)
          .disabled(model.busy)
      }.padding(.horizontal, 32).padding(.top, 26)
      ScrollView {
        VStack(alignment: .leading, spacing: 24) {
          HStack(spacing: 8) {
            ForEach(steps.indices, id: \.self) { index in
              Capsule().fill(index <= progress.step ? KedvioStyle.meter : KedvioStyle.border)
                .frame(width: 28, height: 3).accessibilityHidden(true)
            }
            Text("\(progress.step + 1) of \(steps.count) · \(steps[progress.step])")
              .font(.system(size: 11, weight: .medium)).foregroundStyle(KedvioStyle.secondary)
          }
          VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.system(size: 32, weight: .bold)).tracking(-0.6)
              .accessibilityAddTraits(.isHeader)
            Text(subtitle).font(.system(size: 14)).foregroundStyle(KedvioStyle.secondary)
              .fixedSize(horizontal: false, vertical: true)
          }
          content
        }.frame(maxWidth: 680, alignment: .leading)
          .padding(.horizontal, 32).padding(.vertical, 32)
          .frame(maxWidth: .infinity)
      }
      HStack {
        if progress.step > 0 { Button("Back") { move(-1) }.disabled(model.busy) }
        Spacer()
        if progress.step == 1 && model.inspection.value == nil {
          Button("Continue without a core") { move(1) }.disabled(model.busy)
        } else {
          Button(primaryTitle) {
            if progress.step < 3 {
              move(1)
            } else {
              finish(progress.selectedClient == nil ? .dashboard : .integrations)
            }
          }.buttonStyle(KedvioPrimaryButtonStyle()).disabled(model.busy)
        }
      }.padding(.horizontal, 32).padding(.vertical, 22)
    }
  }
  private var title: String {
    switch progress.step {
    case 0: return "Less noise. More room to build."
    case 1:
      if model.inspection.isStale { return "Let’s check your core." }
      return model.inspection.value == nil
        ? "Connect your Kedvio core." : "Your core is already here."
    case 2: return "Make it work with your tools."
    default: return "Your next step is yours."
    }
  }
  private var subtitle: String {
    switch progress.step {
    case 0:
      return "Bring your coding tools, local results and workspace context together in one place."
    case 1:
      return
        "The same independent CLI powers the app and terminal. Opening the app changes no integration."
    case 2:
      return
        "Choose a client to review its setup next, or explore first. Existing configuration is preserved."
    default:
      return progress.selectedClient == nil
        ? "Explore the dashboard now. You can configure tools and pack a workspace whenever you need them."
        : "Your selected client opens next. Inspect its available actions and review every change before applying it."
    }
  }
  private var primaryTitle: String {
    if progress.step == 0 { return "Get started" }
    if progress.step == 1 && model.inspection.value == nil { return "Continue without a core" }
    if progress.step < 3 { return "Continue" }
    return progress.selectedClient == nil ? "Go to overview" : "Review client setup"
  }
  @ViewBuilder private var content: some View {
    switch progress.step {
    case 0:
      VStack(spacing: 12) {
        benefit(
          "Local by design", "Your reports stay on this Mac. Measurement is optional.",
          "lock.shield")
        benefit(
          "One core, two ways in",
          "Use the terminal, the app, or both. Your configured tools work independently.",
          "terminal")
        benefit(
          "Context when you need it",
          "Choose a workspace only when you want to inspect and export a bundle.", "shippingbox")
      }
    case 1:
      OnboardingView(model: model)
      if model.inspection.value == nil {
        ForEach(model.existingEngines, id: \.path) { candidate in
          KedvioPanel {
            VStack(alignment: .leading, spacing: 10) {
              Text("Existing CLI candidate").font(.system(size: 12, weight: .semibold))
              SelectablePath(path: candidate.path)
              Button("Use and inspect this CLI") { model.selectExistingEngine(candidate) }
                .disabled(model.busy)
            }
          }
        }
        Button("Choose a different connection…") { finish(.settings) }.buttonStyle(.borderless)
      }
      if model.refreshing { ProgressView("Reading your existing setup…").controlSize(.small) }
      if let error = model.inspection.error { InlineNotice(message: error) }
    case 2:
      VStack(spacing: 10) {
        ForEach(["claude", "codex", "opencode"], id: \.self) { client in
          Button {
            progress.selectedClient = progress.selectedClient == client ? nil : client
          } label: {
            HStack(spacing: 14) {
              ClientGlyph(client: client)
              VStack(alignment: .leading, spacing: 4) {
                Text(clientTitle(client)).font(.system(size: 14, weight: .semibold))
                Text(clientSummary(client)).font(.system(size: 12)).foregroundStyle(
                  KedvioStyle.secondary)
              }
              Spacer()
              Image(
                systemName: progress.selectedClient == client ? "checkmark.circle.fill" : "circle"
              )
              .foregroundStyle(
                progress.selectedClient == client ? KedvioStyle.accent : KedvioStyle.secondary)
            }.padding(18).background { ReadingSurface() }
          }.buttonStyle(.plain).accessibilityAddTraits(
            progress.selectedClient == client ? [.isSelected] : [])
        }
      }
    default:
      benefit(
        model.inspection.value == nil
          ? "Core setup can wait"
          : model.inspection.isStale ? "Core inspection needs a refresh" : "Your core is connected",
        model.inspection.value == nil
          ? "Install or select a core from Settings before running workspace tools."
          : "Your existing installation and measurement choices stay intact.", "cpu")
      benefit(
        "You stay in control",
        "Configuration always opens a review. Nothing was enabled by this introduction.",
        "checkmark.shield")
    }
  }
  private func benefit(_ title: String, _ message: String, _ symbol: String) -> some View {
    KedvioPanel {
      HStack(alignment: .top, spacing: 14) {
        Image(systemName: symbol).font(.system(size: 20)).foregroundStyle(KedvioStyle.accent)
          .frame(width: 28).padding(.top, 2).accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 5) {
          Text(title).font(.system(size: 14, weight: .semibold))
          Text(message).font(.system(size: 12)).foregroundStyle(KedvioStyle.secondary)
            .fixedSize(horizontal: false, vertical: true)
        }
      }
    }
  }
  private func clientTitle(_ client: String) -> String {
    switch client {
    case "claude": return "Claude Code"
    case "codex": return "Codex"
    default: return "OpenCode"
    }
  }
  private func clientSummary(_ client: String) -> String {
    guard let core = model.inspection.value else { return "Core inspection needed" }
    return ClientGroup.group(core.integrations).first { $0.client == client }?.summary
      ?? "Not configured"
  }
  private func move(_ offset: Int) {
    withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) { progress.step += offset }
  }
  private func finish(_ section: AppSection) {
    model.finishWelcome()
    openSection(section, section == .integrations ? progress.selectedClient : nil)
  }
}

private final class FirstRunProgress: ObservableObject {
  @Published var step = 0
  @Published var selectedClient: String?
}
