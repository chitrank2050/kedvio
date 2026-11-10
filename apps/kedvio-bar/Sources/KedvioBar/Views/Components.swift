import AppKit
import SwiftUI

/// Semantic colors adapt together instead of depending on a user's accent preference.
enum KedvioStyle {
  // Shared opaque content colors keep the reading layer consistent.
  static let ink = adaptive(0x202127, 0xF4F4F6)
  static let secondary = adaptive(0x565962, 0xC3C5CF)
  static let canvas = adaptive(0xF5F5F4, 0x202123)
  static let surface = adaptive(0xFFFFFF, 0x2B2C30)
  static let sidebar = adaptive(0xECEDEB, 0x1C1D1F)
  /// Decorative grouping — never the only essential control boundary.
  static let quietSeparator = adaptive(0xD2D4D8, 0x51535A)
  /// Where a custom control needs a visible boundary.
  static let controlBoundary = adaptive(0x7C808A, 0x8A8D99)
  static let selected = adaptive(0xE5E6EB, 0x373941)
  static let accent = adaptive(0x4B48C6, 0xBAB8FF)
  /// Foreground on top of a brand-action background.
  static let onBrandAction = adaptive(0xFFFFFF, 0x24205B)
  static let soft = adaptive(0xEEEEFA, 0x2D2B40)
  static let meter = adaptive(0x625ED4, 0xA7A3F2)
  /// Confirmed success is distinct from action and selection colors.
  static let success = adaptive(0x18704C, 0x86D4A8)
  static let warning = adaptive(0x825214, 0xEBC58B)
  static let errorText = adaptive(0xB42318, 0xFDA29B)
  private static func adaptive(_ light: UInt32, _ dark: UInt32) -> Color {
    Color(
      nsColor: NSColor(name: nil) { appearance in
        let value = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
        return NSColor(
          srgbRed: Double((value >> 16) & 255) / 255,
          green: Double((value >> 8) & 255) / 255, blue: Double(value & 255) / 255, alpha: 1)
      })
  }
}

/// A subdued native backdrop is reserved for navigation; reading content stays opaque.
struct WindowMaterial: View {
  var material: NSVisualEffectView.Material = .sidebar
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  @Environment(\.colorSchemeContrast) private var contrast
  var body: some View {
    if reduceTransparency || contrast == .increased {
      KedvioStyle.sidebar
    } else {
      NativeWindowMaterial(material: material)
        .overlay(KedvioStyle.sidebar.opacity(0.65))
    }
  }
}

private struct NativeWindowMaterial: NSViewRepresentable {
  let material: NSVisualEffectView.Material
  func makeNSView(context: Context) -> NSVisualEffectView {
    let view = NSVisualEffectView()
    view.blendingMode = .behindWindow
    view.state = .followsWindowActiveState
    view.material = material
    return view
  }
  func updateNSView(_ view: NSVisualEffectView, context: Context) { view.material = material }
}

/// Content groups inherit the window's depth without stacking extra blur passes.
struct ReadingSurface: View {
  var radius: CGFloat = KedvioGeometry.surfaceRadius
  @Environment(\.colorSchemeContrast) private var contrast
  var body: some View {
    RoundedRectangle(cornerRadius: radius)
      .fill(
        KedvioStyle.surface
      )
      .overlay {
        RoundedRectangle(cornerRadius: radius).strokeBorder(
          contrast == .increased ? KedvioStyle.secondary : KedvioStyle.quietSeparator.opacity(0.55))
      }
  }
}

/// Reusable setting rows keep labels, explanations and actions on one readable baseline.
struct SettingsRow<Control: View>: View {
  let symbol: String
  let title: String
  var subtitle: String? = nil
  @ViewBuilder var control: Control
  var body: some View {
    HStack(spacing: KedvioSpacing.medium) {
      KedvioIcon(symbol: symbol)
      VStack(alignment: .leading, spacing: KedvioSpacing.tight) {
        Text(title).font(KedvioTypography.bodyEmphasis)
        if let subtitle {
          Text(subtitle).font(KedvioTypography.caption).foregroundStyle(KedvioStyle.secondary)
        }
      }.frame(maxWidth: .infinity, alignment: .leading)
      control
    }.padding(.horizontal, KedvioSpacing.content).padding(.vertical, KedvioSpacing.medium)
  }
}

/// Standard Button actions and keyboard behavior share one visual treatment.
struct KedvioPrimaryButtonStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    KedvioButtonSurface(role: .primary, pressed: configuration.isPressed) { configuration.label }
  }
}

struct KedvioSecondaryButtonStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    KedvioButtonSurface(role: .secondary, pressed: configuration.isPressed) { configuration.label }
  }
}

struct KedvioRowButtonStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    KedvioButtonSurface(role: .row, pressed: configuration.isPressed) { configuration.label }
  }
}

private final class ButtonHoverState: ObservableObject {
  @Published var active = false
}

private struct KedvioButtonSurface<Content: View>: View {
  enum Role { case primary, secondary, row }
  let role: Role
  let pressed: Bool
  @ViewBuilder var content: Content
  @StateObject private var hover = ButtonHoverState()
  @Environment(\.isEnabled) private var enabled
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @Environment(\.colorSchemeContrast) private var contrast
  private var highlighted: Bool { enabled && (pressed || hover.active) }
  var body: some View {
    content.font(KedvioTypography.bodyEmphasis)
      .padding(.horizontal, role == .row ? 0 : KedvioSpacing.medium)
      .padding(.vertical, role == .row ? 0 : KedvioSpacing.small)
      .frame(minHeight: role == .row ? 0 : KedvioGeometry.controlHeight)
      .foregroundStyle(role == .primary ? KedvioStyle.onBrandAction : KedvioStyle.ink)
      .background {
        RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius).fill(
          role == .primary
            ? KedvioStyle.accent
            : highlighted ? KedvioStyle.selected : role == .row ? Color.clear : KedvioStyle.surface)
      }
      .overlay {
        if role == .secondary {
          RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius).strokeBorder(
            KedvioStyle.controlBoundary.opacity(contrast == .increased || highlighted ? 1 : 0.7))
        } else if role == .primary && highlighted {
          RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius).fill(
            KedvioStyle.onBrandAction.opacity(pressed ? 0.12 : 0.06)
          )
          .allowsHitTesting(false)
        }
      }
      .contentShape(RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius))
      .opacity(enabled ? 1 : 0.45)
      .onHover { hover.active = $0 }
      .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: highlighted)
  }
}

/// A shared page rhythm keeps layouts aligned across every destination.
struct PageContent<Content: View>: View {
  var maximumWidth: CGFloat = 1000
  @ViewBuilder var content: Content
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.section) { content }.scrollTargetLayout()
      .padding(KedvioSpacing.page)
      .frame(maxWidth: maximumWidth, alignment: .leading).frame(maxWidth: .infinity)
  }
}

/// Local disclosure state uses the same CLT-compatible observation as app navigation.
final class DisclosureState: ObservableObject {
  @Published var expanded = false
}

/// Shared reading groups retain separation and accessible opaque fallbacks.
struct KedvioPanel<Content: View>: View {
  var inset: CGFloat = KedvioSpacing.content
  @ViewBuilder var content: Content
  var body: some View {
    content.padding(inset).frame(maxWidth: .infinity, alignment: .leading)
      .background { ReadingSurface() }
  }
}

struct PageHeading: View {
  let title: String
  let subtitle: String
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.small) {
      Text(title).font(KedvioTypography.title).accessibilityAddTraits(.isHeader)
      Text(subtitle).font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary).fixedSize(
        horizontal: false, vertical: true)
    }
  }
}

enum StatusTone {
  case neutral, verified, warning, error
  var color: Color {
    switch self {
    case .neutral: return KedvioStyle.secondary
    case .verified: return KedvioStyle.success
    case .warning: return KedvioStyle.warning
    case .error: return KedvioStyle.errorText
    }
  }
  var symbol: String {
    switch self {
    case .neutral: return "minus.circle"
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
      .font(KedvioTypography.detail.weight(.medium)).foregroundStyle(tone.color)
      .padding(.horizontal, KedvioSpacing.small).padding(.vertical, KedvioSpacing.tight)
      .background(
        tone.color.opacity(0.11), in: RoundedRectangle(cornerRadius: KedvioGeometry.controlRadius)
      )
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
      Image(systemName: symbol).foregroundStyle(KedvioStyle.secondary)
    }
    .font(KedvioTypography.body).foregroundStyle(KedvioStyle.secondary).accessibilityElement(
      children: .combine)
  }
}

struct EmptyState: View {
  let title: String
  let message: String
  let symbol: String
  var body: some View {
    VStack(alignment: .leading, spacing: KedvioSpacing.medium) {
      KedvioIcon(symbol: symbol, prominent: true, tint: KedvioStyle.accent)
      Text(title).font(.system(size: 18, weight: .semibold))
      Text(message).foregroundStyle(KedvioStyle.secondary).fixedSize(
        horizontal: false, vertical: true)
    }.frame(maxWidth: .infinity, alignment: .leading)
  }
}

struct SelectablePath: View {
  let path: String
  var body: some View {
    Text(path).font(.caption.monospaced()).foregroundStyle(KedvioStyle.secondary)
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
  var markOnly = false
  var body: some View {
    HStack(spacing: KedvioSpacing.small) {
      Text("K").font(.system(size: compact ? 18 : 21, weight: .bold, design: .rounded))
        .foregroundStyle(KedvioStyle.ink).frame(width: compact ? 28 : 32, height: compact ? 28 : 32)
        .background(KedvioStyle.surface, in: RoundedRectangle(cornerRadius: 9))
        .overlay(alignment: .bottom) {
          Capsule().fill(KedvioStyle.accent).frame(width: 13, height: 2).padding(.bottom, 5)
        }.accessibilityHidden(true)
      if !markOnly { Text("Kedvio").font(.system(size: compact ? 16 : 18, weight: .semibold)) }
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
    case "vscode": return "curlybraces"
    case "antigravity": return "sparkles"
    default: return "app.connected.to.app.below.fill"
    }
  }
  var body: some View {
    KedvioIcon(symbol: symbol, tint: client == "claude" ? .orange : KedvioStyle.secondary)
  }
}

/// A static coverage bar avoids platform-dependent progress indicator tinting.
struct CacheShareBar: View {
  let share: Double
  var body: some View {
    GeometryReader { geometry in
      ZStack(alignment: .leading) {
        Capsule().fill(Color.primary.opacity(0.09))
        Capsule().fill(KedvioStyle.meter)
          .frame(width: geometry.size.width * max(0, min(1, share / 100)))
      }
    }.frame(height: 6).accessibilityElement()
      .accessibilityValue(String(format: "%.1f percent", share))
  }
}
