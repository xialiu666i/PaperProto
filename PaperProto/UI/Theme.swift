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

enum Lanyu {
    static let canvas = Color(white: 0.055)
    static let surface = Color(white: 0.107)
    static let lime = Color(red: 0.84, green: 1, blue: 0.16)
    static let muted = Color(white: 0.7)
    static let coral = Color(red: 1, green: 0.39, blue: 0.42)
}

struct BrandLabel: View {
    var body: some View {
        HStack(spacing: 10) {
            Image("Brand")
                .resizable()
                .frame(width: 40, height: 40)
                .clipShape(RoundedRectangle(cornerRadius: 12))
                .accessibilityHidden(true)
            Text("岚屿")
                .font(.title.bold())
                .tracking(2)
        }
        .accessibilityAddTraits(.isHeader)
    }
}

struct GlassIconLabel: View {
    let systemName: String
    var active: Bool = false

    var body: some View {
        Image(systemName: systemName)
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(active ? Lanyu.coral : Color.white)
            .frame(width: 44, height: 44)
            .background(.black.opacity(0.55), in: Circle())
            .overlay(Circle().strokeBorder(.white.opacity(0.18)))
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

struct ResolutionBadge: View {
    let tier: PaperPhoto.ResolutionTier

    var body: some View {
        Text(tier.label)
            .font(.system(size: 11, weight: .heavy, design: .rounded))
            .foregroundStyle(tier == .k5 ? Lanyu.lime : Color.white)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(.black.opacity(0.66), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
    }
}
