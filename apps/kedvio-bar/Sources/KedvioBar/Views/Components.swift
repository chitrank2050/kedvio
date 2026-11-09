import AppKit
import SwiftUI

/// Semantic colors adapt together instead of depending on a user's accent preference.
enum KedvioStyle {
  // Shared opaque content colors keep the reading layer consistent.
  static let ink = adaptive(0x202127, 0xF4F4F6)
  static let secondary = adaptive(0x565962, 0xC3C5CF)
  static let canvas = adaptive(0xF5F5F7, 0x1D1E23)
  static let surface = adaptive(0xFFFFFF, 0x25262D)
  static let sidebar = adaptive(0xEEEEF2, 0x191A1F)
  /// Decorative grouping — never the only essential control boundary.
  static let quietSeparator = adaptive(0xC8CBD2, 0x5D606C)
  /// Where a custom control needs a visible boundary.
  static let controlBoundary = adaptive(0x7C808A, 0x8A8D99)
  static let selected = adaptive(0xE2EEE9, 0x2E453D)
  static let accent = adaptive(0x176B50, 0xA7E6CB)
  /// Foreground on top of a brand-action background.
  static let onBrandAction = adaptive(0xFFFFFF, 0x143527)
  static let soft = adaptive(0xEDF5F1, 0x23352E)
  static let meter = adaptive(0x469B79, 0x83D9B2)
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

/// Material belongs to navigation and controls, with opaque accessibility and older-system fallbacks.
struct KedvioGlass: ViewModifier {
  var radius: CGFloat = 12
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  @Environment(\.colorSchemeContrast) private var contrast
  @ViewBuilder func body(content: Content) -> some View {
    if reduceTransparency || contrast == .increased {
      content.background(KedvioStyle.surface, in: RoundedRectangle(cornerRadius: radius))
        .overlay(
          RoundedRectangle(cornerRadius: radius).strokeBorder(KedvioStyle.secondary.opacity(0.6)))
    } else if #available(macOS 26.0, *) {
      content.glassEffect(.regular, in: RoundedRectangle(cornerRadius: radius))
    } else {
      content.background(.regularMaterial, in: RoundedRectangle(cornerRadius: radius))
    }
  }
}

/// One system backdrop blends with the desktop, rather than simulating glass with a flat tint.
struct WindowMaterial: View {
  var material: NSVisualEffectView.Material = .windowBackground
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  @Environment(\.colorSchemeContrast) private var contrast
  var body: some View {
    if reduceTransparency || contrast == .increased {
      KedvioStyle.canvas
    } else {
      NativeWindowMaterial(material: material)
        .overlay(KedvioStyle.canvas.opacity(material == .popover ? 0.45 : 0.10))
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
  var radius: CGFloat = 12
  @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
  @Environment(\.colorSchemeContrast) private var contrast
  @Environment(\.colorScheme) private var scheme
  var body: some View {
    RoundedRectangle(cornerRadius: radius)
      .fill(
        KedvioStyle.surface
      )
      .overlay {
        RoundedRectangle(cornerRadius: radius).strokeBorder(
          contrast == .increased ? KedvioStyle.secondary : KedvioStyle.quietSeparator.opacity(0.7))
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
    HStack(spacing: 12) {
      Image(systemName: symbol).font(.system(size: 15, weight: .medium))
        .foregroundStyle(KedvioStyle.secondary).frame(width: 30, height: 30)
        .background(KedvioStyle.canvas, in: RoundedRectangle(cornerRadius: 9))
        .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: 3) {
        Text(title).font(.system(size: 13, weight: .medium))
        if let subtitle {
          Text(subtitle).font(.system(size: 12)).foregroundStyle(KedvioStyle.secondary)
        }
      }.frame(maxWidth: .infinity, alignment: .leading)
      control
    }.padding(.horizontal, 16).padding(.vertical, 13)
  }
}

/// Native button semantics with stable semantic colors in both appearances.
struct KedvioPrimaryButtonStyle: ButtonStyle {
  @Environment(\.isEnabled) private var enabled
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.font(.system(size: 13, weight: .medium))
      .padding(.horizontal, 12).padding(.vertical, 7)
      .foregroundStyle(KedvioStyle.onBrandAction)
      .background(KedvioStyle.accent, in: RoundedRectangle(cornerRadius: 8))
      .opacity(enabled ? (configuration.isPressed ? 0.8 : 1) : 0.4)
      .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
  }
}

struct KedvioSecondaryButtonStyle: ButtonStyle {
  @Environment(\.isEnabled) private var enabled
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.font(.system(size: 13, weight: .medium))
      .padding(.horizontal, 11).padding(.vertical, 6)
      .foregroundStyle(KedvioStyle.ink)
      .background(
        configuration.isPressed ? KedvioStyle.selected : KedvioStyle.surface,
        in: RoundedRectangle(cornerRadius: 8)
      )
      .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(KedvioStyle.controlBoundary))
      .opacity(enabled ? 1 : 0.4)
      .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: configuration.isPressed)
  }
}

/// A shared page rhythm keeps layouts aligned across every destination.
struct PageContent<Content: View>: View {
  var maximumWidth: CGFloat = 1000
  @ViewBuilder var content: Content
  var body: some View {
    VStack(alignment: .leading, spacing: 24) { content }
      .padding(.horizontal, 24).padding(.vertical, 24)
      .frame(maxWidth: maximumWidth, alignment: .leading).frame(maxWidth: .infinity)
  }
}

/// Local disclosure state uses the same CLT-compatible observation as app navigation.
final class DisclosureState: ObservableObject {
  @Published var expanded = false
}

/// Shared reading groups retain separation and accessible opaque fallbacks.
struct KedvioPanel<Content: View>: View {
  var inset: CGFloat = 18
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
    VStack(alignment: .leading, spacing: 6) {
      Text(title).font(.system(size: 24, weight: .semibold)).accessibilityAddTraits(.isHeader)
      Text(subtitle).font(.callout).foregroundStyle(KedvioStyle.secondary).fixedSize(
        horizontal: false, vertical: true)
    }
  }
}

enum StatusTone {
  case neutral, verified, warning, error
  var color: Color {
    switch self {
    case .neutral: return KedvioStyle.secondary
    case .verified: return KedvioStyle.accent
    case .warning: return KedvioStyle.warning
    case .error: return KedvioStyle.errorText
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
      .font(.system(size: 11, weight: .medium)).foregroundStyle(tone.color)
      .padding(.horizontal, 8).padding(.vertical, 4)
      .background(tone.color.opacity(0.11), in: RoundedRectangle(cornerRadius: 6))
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
    .font(.callout).foregroundStyle(KedvioStyle.secondary).accessibilityElement(children: .combine)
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
        .background(KedvioStyle.soft, in: RoundedRectangle(cornerRadius: 16))
        .accessibilityHidden(true)
      Text(title).font(.title2.weight(.semibold))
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
    HStack(spacing: 9) {
      Text("K").font(.system(size: compact ? 18 : 21, weight: .bold, design: .rounded))
        .foregroundStyle(KedvioStyle.ink).frame(width: compact ? 28 : 32, height: compact ? 28 : 32)
        .background(KedvioStyle.surface, in: RoundedRectangle(cornerRadius: 9))
        .overlay(alignment: .bottom) {
          Capsule().fill(KedvioStyle.meter).frame(width: 13, height: 2).padding(.bottom, 5)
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
        Capsule().fill(KedvioStyle.meter)
          .frame(width: geometry.size.width * max(0, min(1, share / 100)))
      }
    }.frame(height: 6).accessibilityElement()
      .accessibilityValue(String(format: "%.1f percent", share))
  }
}
