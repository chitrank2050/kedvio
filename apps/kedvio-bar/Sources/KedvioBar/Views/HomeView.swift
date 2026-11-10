import SwiftUI

/// Home prioritizes the next useful action; missing optional telemetry is not a failure.
struct HomeView: View {
  @ObservedObject var model: AppModel
  @ObservedObject var navigation: AppNavigation
  let openSection: (AppSection, String?) -> Void
  var resumeSetup: (() -> Void)? = nil
  private var groups: [ClientGroup] {
    ClientGroup.group(model.inspection.value?.integrations ?? [])
  }
  private var configured: [ClientGroup] {
    groups.filter { $0.configuredCount > 0 || $0.needsReview }
  }
  private var hasResults: Bool {
    model.ordinary.value?.eventCount ?? 0 > 0
      || model.cache.value?.clients.contains(where: { ($0.observations?.accepted ?? 0) > 0 })
        == true
  }
  var body: some View {
    ScrollView {
      PageContent {
        VStack(alignment: .leading, spacing: 12) {
          ReadinessView(model: model, navigate: openSection)
          if let resumeSetup {
            Button("Resume setup", action: resumeSetup).buttonStyle(.borderless)
          }
        }.id("readiness")
        if !configured.isEmpty {
          VStack(alignment: .leading, spacing: 12) {
            HStack {
              Text("Connected clients").font(KedvioTypography.section)
              Spacer()
              Button("Manage") { openSection(.integrations, nil) }.buttonStyle(.borderless)
            }
            VStack(spacing: 0) {
              ForEach(configured) { group in
                Button {
                  openSection(.integrations, group.client)
                } label: {
                  HStack(spacing: 12) {
                    ClientGlyph(client: group.client)
                    Text(group.title).font(KedvioTypography.bodyEmphasis)
                    Spacer()
                    Text(group.summary).font(KedvioTypography.caption).foregroundStyle(
                      KedvioStyle.secondary)
                    Image(systemName: "chevron.right").font(KedvioTypography.detail)
                  }.padding(.vertical, 12).contentShape(Rectangle())
                }.buttonStyle(KedvioRowButtonStyle())
                if group.id != configured.last?.id { Divider().padding(.leading, 44) }
              }
            }
          }.id("clients")
        }
        Button {
          openSection(.context, nil)
        } label: {
          HStack(spacing: 12) {
            KedvioIcon(symbol: "doc.text.magnifyingglass")
            VStack(alignment: .leading, spacing: 4) {
              Text("Prepare workspace context").font(KedvioTypography.bodyEmphasis)
              Text("Choose a workspace, review and export.").font(KedvioTypography.caption)
                .foregroundStyle(KedvioStyle.secondary)
            }
            Spacer()
            Image(systemName: "chevron.right").font(KedvioTypography.detail)
          }.padding(16).background(KedvioStyle.soft, in: RoundedRectangle(cornerRadius: 12))
        }.buttonStyle(KedvioRowButtonStyle()).id("context")
        if hasResults {
          HStack {
            VStack(alignment: .leading, spacing: 4) {
              Text("Local measurement results").font(KedvioTypography.section)
              Text("Estimates and observed cache usage are reported separately.")
                .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
            }
            Spacer()
            Button("View") { openSection(.measurements, nil) }
          }.id("results")
        }
        Text("Local by design. Client configuration and measurement consent stay independent.")
          .font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary).id("privacy")
      }
    }.scrollPosition(
      id: Binding(
        get: { navigation.scrollAnchors[.home] }, set: { navigation.scrollAnchors[.home] = $0 }))
  }
}
