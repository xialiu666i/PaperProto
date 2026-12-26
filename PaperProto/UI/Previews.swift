import SwiftUI

/// 只叠加系统元素。壁纸与设备的安全区由详情页提供，切换预览时沿用同一张图。
struct LockScreenPreview<Controls: View>: View {
    @ViewBuilder let controls: () -> Controls

    var body: some View {
        GeometryReader { proxy in
            let width = proxy.size.width
            let buttonSize = min(54, width * 0.135)

            VStack(spacing: 0) {
                // 按分钟更新，跨过午夜时日期和时钟一起变化。
                TimelineView(.everyMinute) { context in
                    VStack(spacing: -width * 0.035) {
                        Text(context.date.formatted(.dateTime.month(.wide).day().weekday(.wide).locale(Locale(identifier: "zh_CN"))))
                            .font(.system(size: width * 0.051, weight: .semibold))
                        Text(context.date, format: .dateTime.hour(.defaultDigits(amPM: .omitted)).minute(.twoDigits))
                            .font(.system(size: width * 0.32, weight: .semibold, design: .rounded))
                            .fontWidth(.condensed)
                            .tracking(-width * 0.012)
                            .lineLimit(1)
                            .minimumScaleFactor(0.76)
                            .foregroundStyle(LinearGradient(colors: [.white, .white.opacity(0.74)],
                                                            startPoint: .top, endPoint: .bottom))
                    }
                    .foregroundStyle(.white)
                    .shadow(color: .black.opacity(0.23), radius: 10, y: 3)
                    .padding(.horizontal, width * 0.055)
                }
                .padding(.top, max(14, width * 0.205 - proxy.safeAreaInsets.top))
                .allowsHitTesting(false)

                Spacer(minLength: 0)

                ZStack(alignment: .bottom) {
                    controls().frame(width: min(250, width * 0.64))
                    HStack {
                        shortcut("flashlight.off.fill", size: buttonSize)
                        Spacer()
                        shortcut("camera.fill", size: buttonSize)
                    }.allowsHitTesting(false)
                }
                .padding(.horizontal, width * 0.045)
                .padding(.bottom, max(16, width * 0.135 - proxy.safeAreaInsets.bottom))
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func shortcut(_ symbol: String, size: CGFloat) -> some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.43, weight: .medium))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .glassEffect(.clear.tint(.black.opacity(0.34)), in: Circle())
            .accessibilityHidden(true)
            .allowsHitTesting(false)
    }
}

struct HomeScreenPreview<Controls: View>: View {
    let controlsHidden: Bool
    @ViewBuilder let controls: () -> Controls

    var body: some View {
        GeometryReader { proxy in
            let size = min(68, proxy.size.width * 0.156)
            VStack(spacing: 0) {
                TimelineView(.everyMinute) { context in
                    VStack(spacing: size * 0.34) {
                        row([.calendar, .photos, .camera, .weather], size: size, date: context.date)
                        row([.clock, .notes, .mail, .lanyu], size: size, date: context.date)
                    }
                }
                .padding(.top, max(14, proxy.size.width * 0.2 - proxy.safeAreaInsets.top))
                .allowsHitTesting(false)

                Spacer(minLength: 0)

                ZStack {
                    controls()
                    if controlsHidden {
                        Label("搜索", systemImage: "magnifyingglass")
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 12)
                            .frame(height: 30)
                            .glassEffect(.clear.tint(.black.opacity(0.26)), in: Capsule())
                            .accessibilityHidden(true)
                            .allowsHitTesting(false)
                    }
                }
                .frame(width: min(224, proxy.size.width * 0.56))
                .padding(.bottom, 14)

                row([.phone, .browser, .messages, .music], size: size)
                    .padding(.vertical, size * 0.23)
                    .glassEffect(.regular, in: RoundedRectangle(cornerRadius: size * 0.62))
                    .allowsHitTesting(false)
            }
            .padding(.horizontal, 12)
            // Dock 延伸到手势区，模式切换仍保持在安全区内。
            .padding(.bottom, 12 - proxy.safeAreaInsets.bottom)
        }
    }

    private func row(_ apps: [PreviewApp], size: CGFloat, date: Date? = nil) -> some View {
        HStack(spacing: 0) {
            ForEach(apps, id: \.self) { app in
                VStack(spacing: 5) {
                    app.icon(date: date ?? .now, size: size)
                    if date != nil {
                        Text(app.rawValue)
                            .font(.system(size: size * 0.195, weight: .medium))
                            .foregroundStyle(.white)
                            .shadow(color: .black.opacity(0.8), radius: 2, y: 1)
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
        .accessibilityHidden(true)
    }
}

private enum PreviewApp: String {
    case calendar = "日历", photos = "照片", camera = "相机", weather = "天气"
    case clock = "时钟", notes = "备忘录", mail = "邮件", lanyu = "岚屿"
    case phone = "电话", browser = "浏览器", messages = "信息", music = "音乐"

    func icon(date: Date, size: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: size * 0.226, style: .continuous)
        return ZStack {
            Color.white
            artwork(date: date, size: size)
        }
        .frame(width: size, height: size)
        .clipShape(shape)
        .overlay(shape.strokeBorder(.white.opacity(0.32), lineWidth: 0.7))
        .shadow(color: .black.opacity(0.18), radius: 3, y: 2)
    }

    @ViewBuilder
    private func artwork(date: Date, size: CGFloat) -> some View {
        switch self {
        case .calendar:
            VStack(spacing: -size * 0.04) {
                Text(date.formatted(.dateTime.weekday(.wide).locale(Locale(identifier: "zh_CN"))))
                    .font(.system(size: size * 0.18, weight: .semibold))
                    .foregroundStyle(.red)
                // 只显示日号，避免部分地区格式自动追加“日”而挤出图标。
                Text(String(Calendar.current.component(.day, from: date)))
                    .font(.system(size: size * 0.59, weight: .light))
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .foregroundStyle(.black)
            }
        case .photos:
            ForEach(0..<8) { index in
                Capsule()
                    .fill(Color(hue: Double(index) / 8, saturation: 0.91, brightness: 1).opacity(0.76))
                    .frame(width: size * 0.23, height: size * 0.42)
                    .offset(y: -size * 0.23)
                    .rotationEffect(.degrees(Double(index) * 45))
            }
        case .camera:
            LinearGradient(colors: [.init(white: 0.94), .init(white: 0.64)], startPoint: .top, endPoint: .bottom)
            Image(systemName: "camera.fill").foregroundStyle(.black).font(.system(size: size * 0.57))
        case .weather:
            LinearGradient(colors: [.blue, .cyan], startPoint: .top, endPoint: .bottom)
            Image(systemName: "cloud.sun.fill")
                .symbolRenderingMode(.palette)
                .foregroundStyle(.white, .yellow)
                .font(.system(size: size * 0.56))
        case .clock:
            Color.black
            Circle().fill(.white).padding(size * 0.06)
            ForEach(0..<12) { index in
                Capsule().fill(.black).frame(width: 1.5, height: size * 0.067)
                    .offset(y: -size * 0.38)
                    .rotationEffect(.degrees(Double(index) * 30))
            }
            let minutes = Double(Calendar.current.component(.minute, from: date))
            let hours = Double(Calendar.current.component(.hour, from: date))
            hand(length: size * 0.23, degrees: 30 * hours + minutes / 2)
            hand(length: size * 0.33, degrees: 6 * minutes)
            Circle().fill(.orange).frame(width: 4, height: 4)
        case .notes:
            VStack(spacing: size * 0.19) {
                Rectangle().fill(.yellow.gradient).frame(height: size * 0.28)
                Divider()
                Divider()
            }
            .frame(maxHeight: .infinity, alignment: .top)
            .environment(\.colorScheme, .light)
        case .lanyu:
            Image("Brand").resizable()
        case .browser:
            Image(systemName: "safari.fill")
                .symbolRenderingMode(.multicolor)
                .foregroundStyle(.blue)
                .font(.system(size: size * 0.86))
        case .phone:
            symbol("phone.fill", color: .green, size: size)
        case .messages:
            symbol("message.fill", color: .green, size: size)
        case .mail:
            symbol("envelope.fill", color: .blue, size: size)
        case .music:
            symbol("music.note", color: .pink, size: size)
        }
    }

    private func symbol(_ name: String, color: Color, size: CGFloat) -> some View {
        Rectangle().fill(color.gradient)
            .overlay {
                Image(systemName: name)
                    .font(.system(size: size * 0.55, weight: .medium))
                    .foregroundStyle(.white)
            }
    }

    private func hand(length: CGFloat, degrees: Double) -> some View {
        Capsule().fill(.black).frame(width: 3, height: length)
            .offset(y: -length / 2)
            .rotationEffect(.degrees(degrees))
    }
}
