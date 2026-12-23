import SwiftUI
import UIKit

extension Color {
    init?(hex: String?) {
        guard let hex else { return nil }
        var s = hex.trimmingCharacters(in: .whitespacesAndNewlines)
        if s.hasPrefix("#") { s.removeFirst() }
        guard s.count == 6 || s.count == 8, let value = UInt64(s, radix: 16) else { return nil }
        let r: Double
        let g: Double
        let b: Double
        let a: Double
        if s.count == 8 {
            r = Double((value >> 24) & 0xFF) / 255
            g = Double((value >> 16) & 0xFF) / 255
            b = Double((value >> 8) & 0xFF) / 255
            a = Double(value & 0xFF) / 255
        } else {
            r = Double((value >> 16) & 0xFF) / 255
            g = Double((value >> 8) & 0xFF) / 255
            b = Double(value & 0xFF) / 255
            a = 1
        }
        self.init(.sRGB, red: r, green: g, blue: b, opacity: a)
    }
}

enum Haptics {
    static func tap() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
    }

    static func success() {
        UINotificationFeedbackGenerator().notificationOccurred(.success)
    }

    static func error() {
        UINotificationFeedbackGenerator().notificationOccurred(.error)
    }
}

/// 半透明毛玻璃圆形图标（macOS 版 pap.er 的「精致小按钮」在 iOS 上的对应物）
struct GlassIconLabel: View {
    let systemName: String
    var active: Bool = false

    var body: some View {
        Image(systemName: systemName)
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(active ? Color.black : Color.white)
            .frame(width: 40, height: 40)
            .background {
                if active {
                    Circle().fill(Color.white)
                } else {
                    Circle().fill(.ultraThinMaterial)
                }
            }
    }
}

struct GlassIconButton: View {
    let systemName: String
    var active: Bool = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            GlassIconLabel(systemName: systemName, active: active)
        }
        .buttonStyle(.plain)
    }
}

/// 深色界面下的开关：开 = 白底黑钮，关 = 半透明底白钮
struct PaperToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 12) {
            configuration.label
            Spacer(minLength: 8)
            Button {
                Haptics.tap()
                withAnimation(.snappy(duration: 0.2)) { configuration.isOn.toggle() }
            } label: {
                ZStack(alignment: configuration.isOn ? .trailing : .leading) {
                    Capsule()
                        .fill(configuration.isOn ? Color.white : Color.white.opacity(0.18))
                        .frame(width: 50, height: 30)
                    Circle()
                        .fill(configuration.isOn ? Color.black : Color.white.opacity(0.85))
                        .frame(width: 24, height: 24)
                        .padding(3)
                }
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(.isButton)
        }
    }
}

/// pap.er 同款分辨率角标：4K 橙色字、5K 蓝色字，深色半透明圆角底
struct ResolutionBadge: View {
    let tier: PaperPhoto.ResolutionTier

    var body: some View {
        Text(tier.label)
            .font(.system(size: 11, weight: .heavy, design: .rounded))
            .foregroundStyle(textColor)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(.black.opacity(0.38), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
    }

    private var textColor: Color {
        switch tier {
        case .k4:
            return Color(red: 1.0, green: 0.65, blue: 0.16)
        case .k5:
            return Color(red: 0.35, green: 0.78, blue: 0.98)
        }
    }
}
