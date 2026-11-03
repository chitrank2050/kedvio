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

/// Shared visual identity uses system glyphs and native colors without image dependencies.
struct KedvioBrand: View {
  var compact = false
  var body: some View {
    HStack(spacing: 10) {
      Text("K").font(.system(size: compact ? 20 : 24, weight: .bold, design: .rounded))
        .foregroundStyle(.primary)
        .frame(width: compact ? 32 : 40, height: compact ? 32 : 40)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 11))
        .overlay(alignment: .bottom) {
          Capsule().fill(.mint).frame(width: 16, height: 3).padding(.bottom, 6)
        }
        .accessibilityHidden(true)
      Text("Kedvio").font(.system(size: compact ? 18 : 21, weight: .semibold))
    }
  }
}

struct ClientGlyph: View {
  let client: String
  private var symbol: String {
    switch client {
    case "claude": return "sun.max"
    case "codex": return "command"
    case "opencode": return "chevron.left.forwardslash.chevron.right"
    default: return "app.connected.to.app.below.fill"
    }
  }
  var body: some View {
    Image(systemName: symbol).font(.system(size: 18, weight: .medium))
      .foregroundStyle(client == "claude" ? Color.orange : Color.primary)
      .frame(width: 28).accessibilityHidden(true)
  }
}

/// A static coverage bar avoids platform-dependent progress indicator tinting.
struct CacheShareBar: View {
  let share: Double
  var body: some View {
    GeometryReader { geometry in
      ZStack(alignment: .leading) {
        Capsule().fill(Color.primary.opacity(0.09))
        Capsule().fill(Color(red: 0.25, green: 0.76, blue: 0.53))
          .frame(width: geometry.size.width * max(0, min(1, share / 100)))
      }
    }.frame(height: 6).accessibilityElement()
      .accessibilityValue(String(format: "%.1f percent", share))
  }
}
