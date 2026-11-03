import SwiftUI

/// Local disclosure state uses the same CLT-compatible observation as app navigation.
final class DisclosureState: ObservableObject {
  @Published var expanded = false
}

/// Quiet, opaque content surfaces keep translucent navigation from competing with data.
struct KedvioPanel<Content: View>: View {
  @Environment(\.colorSchemeContrast) private var contrast
  @ViewBuilder var content: Content
  var body: some View {
    content.padding(20).frame(maxWidth: .infinity, alignment: .leading)
      .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 18))
      .overlay {
        RoundedRectangle(cornerRadius: 18)
          .strokeBorder(Color.primary.opacity(contrast == .increased ? 0.28 : 0.09), lineWidth: 1)
      }
  }
}

struct PageHeading: View {
  let title: String
  let subtitle: String
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(title).font(.system(size: 27, weight: .semibold)).accessibilityAddTraits(.isHeader)
      Text(subtitle).font(.callout).foregroundStyle(.secondary).fixedSize(
        horizontal: false, vertical: true)
    }
  }
}

enum StatusTone {
  case neutral, verified, warning, error
  var color: Color {
    switch self {
    case .neutral: return .secondary
    case .verified: return .green
    case .warning: return .orange
    case .error: return .red
    }
  }
  var symbol: String {
    switch self {
    case .neutral: return "circle.dotted"
    case .verified: return "checkmark.circle.fill"
    case .warning: return "exclamationmark.circle.fill"
    case .error: return "xmark.circle.fill"
    }
  }
}

struct StatusPill: View {
  let title: String
  var tone: StatusTone = .neutral
  var body: some View {
    Label(title, systemImage: tone.symbol)
      .font(.caption.weight(.medium)).foregroundStyle(.primary)
      .padding(.horizontal, 9).padding(.vertical, 5)
      .background(tone.color.opacity(0.11), in: Capsule())
      .accessibilityElement(children: .combine)
  }
}

struct InlineNotice: View {
  let message: String
  var symbol = "info.circle"
  var body: some View {
    Label {
      Text(message).fixedSize(horizontal: false, vertical: true)
    } icon: {
      Image(systemName: symbol).foregroundStyle(.secondary)
    }
    .font(.callout).foregroundStyle(.secondary).accessibilityElement(children: .combine)
  }
}

struct EmptyState: View {
  let title: String
  let message: String
  let symbol: String
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Image(systemName: symbol).font(.system(size: 25, weight: .medium))
        .foregroundStyle(.tint).padding(14)
        .background(Color.accentColor.opacity(0.09), in: RoundedRectangle(cornerRadius: 16))
        .accessibilityHidden(true)
      Text(title).font(.title2.weight(.semibold))
      Text(message).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }.frame(maxWidth: .infinity, alignment: .leading)
  }
}

struct SelectablePath: View {
  let path: String
  var body: some View {
    Text(path).font(.caption.monospaced()).foregroundStyle(.secondary)
      .textSelection(.enabled).lineLimit(2).truncationMode(.middle).help(path)
  }
}

extension ConfigurationState {
  var tone: StatusTone {
    switch self {
    case .configured: return .verified
    case .drifted, .unavailable: return .warning
    case .notConfigured: return .neutral
    }
  }
}
