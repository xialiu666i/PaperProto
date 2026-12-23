import SwiftUI

/// 锁屏效果预览：模拟灵动岛、日期时间、底部快捷按钮
struct LockScreenPreview: View {
    let photo: PaperPhoto
    var onImageLoaded: (() -> Void)? = nil

    private static let dateFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "zh_CN")
        formatter.dateFormat = "M月d日 EEEE"
        return formatter
    }()

    var body: some View {
        GeometryReader { proxy in
            ZStack {
                Color(hex: photo.color) ?? Color.black

                RemoteImage(url: photo.fullURL ?? photo.previewURL, contentMode: .fill, onLoaded: onImageLoaded) {
                    Color.clear
                }
                .frame(width: proxy.size.width, height: proxy.size.height)
                .clipped()

                LinearGradient(
                    colors: [.black.opacity(0.45), .clear, .clear, .black.opacity(0.55)],
                    startPoint: .top,
                    endPoint: .bottom
                )

                VStack(spacing: 0) {
                    Capsule()
                        .fill(.black)
                        .frame(width: 126, height: 37)
                        .padding(.top, 11)

                    // 给顶部的关闭/分享/收藏按钮留出位置
                    Spacer().frame(height: 66)

                    Text(Self.dateFormatter.string(from: Date()))
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(.white.opacity(0.92))
                    Text("9:41")
                        .font(.system(size: 90, weight: .bold))
                        .foregroundStyle(.white)
                        .padding(.top, 2)

                    Spacer()

                    HStack {
                        circleIcon("flashlight.off.fill")
                        Spacer()
                        circleIcon("camera.fill")
                    }
                    .padding(.horizontal, 46)

                    Capsule()
                        .fill(.white)
                        .frame(width: 140, height: 5)
                        .padding(.bottom, 84)
                }
            }
        }
        .ignoresSafeArea()
    }

    private func circleIcon(_ name: String) -> some View {
        Image(systemName: name)
            .font(.system(size: 18, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: 50, height: 50)
            .background(.ultraThinMaterial, in: Circle())
            .background(Color.black.opacity(0.25), in: Circle())
    }
}

/// 桌面效果预览：模拟状态栏、应用图标网格、页面指示点和 Dock
struct HomeScreenPreview: View {
    let photo: PaperPhoto
    var onImageLoaded: (() -> Void)? = nil

    private let icons: [(Color, Color, String)] = [
        (Color(red: 0.35, green: 0.78, blue: 0.98), Color(red: 0.10, green: 0.45, blue: 0.90), "message.fill"),
        (Color(red: 0.40, green: 0.85, blue: 0.45), Color(red: 0.10, green: 0.62, blue: 0.28), "phone.fill"),
        (Color(red: 0.98, green: 0.45, blue: 0.40), Color(red: 0.86, green: 0.20, blue: 0.25), "envelope.fill"),
        (Color(red: 0.98, green: 0.78, blue: 0.30), Color(red: 0.92, green: 0.52, blue: 0.12), "sun.max.fill"),
        (Color(red: 0.55, green: 0.50, blue: 0.95), Color(red: 0.30, green: 0.25, blue: 0.80), "music.note"),
        (Color(red: 0.30, green: 0.75, blue: 0.70), Color(red: 0.10, green: 0.50, blue: 0.50), "map.fill"),
        (Color(red: 0.95, green: 0.95, blue: 0.95), Color(red: 0.72, green: 0.76, blue: 0.82), "calendar"),
        (Color(red: 0.98, green: 0.60, blue: 0.35), Color(red: 0.90, green: 0.35, blue: 0.15), "photo.fill"),
        (Color(red: 0.45, green: 0.85, blue: 0.95), Color(red: 0.15, green: 0.55, blue: 0.85), "cloud.sun.fill"),
        (Color(red: 0.85, green: 0.45, blue: 0.75), Color(red: 0.55, green: 0.20, blue: 0.55), "camera.fill"),
        (Color(red: 0.55, green: 0.80, blue: 0.40), Color(red: 0.25, green: 0.55, blue: 0.20), "leaf.fill"),
        (Color(red: 0.75, green: 0.78, blue: 0.85), Color(red: 0.45, green: 0.48, blue: 0.58), "gearshape.fill")
    ]

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 20), count: 4)

    var body: some View {
        GeometryReader { proxy in
            ZStack {
                Color(hex: photo.color) ?? Color.black

                RemoteImage(url: photo.fullURL ?? photo.previewURL, contentMode: .fill, onLoaded: onImageLoaded) {
                    Color.clear
                }
                .frame(width: proxy.size.width, height: proxy.size.height)
                .clipped()

                LinearGradient(
                    colors: [.black.opacity(0.22), .clear, .black.opacity(0.28)],
                    startPoint: .top,
                    endPoint: .bottom
                )

                VStack(spacing: 0) {
                    // 状态栏时间/电量由真机自己显示，这里只画灵动岛
                    Capsule()
                        .fill(.black)
                        .frame(width: 126, height: 37)
                        .padding(.top, 11)

                    // 给顶部的关闭/分享/收藏按钮留出位置
                    Spacer().frame(height: 66)

                    LazyVGrid(columns: columns, spacing: 22) {
                        ForEach(icons.indices, id: \.self) { index in
                            appIcon(icons[index], size: nil)
                        }
                    }
                    .padding(.horizontal, 26)

                    Spacer()

                    HStack(spacing: 6) {
                        Circle().fill(.white.opacity(0.95)).frame(width: 6, height: 6)
                        Circle().fill(.white.opacity(0.4)).frame(width: 6, height: 6)
                        Circle().fill(.white.opacity(0.4)).frame(width: 6, height: 6)
                    }
                    .padding(.bottom, 12)

                    HStack(spacing: 0) {
                        ForEach(0..<4, id: \.self) { index in
                            appIcon(icons[index + 4], size: 58)
                            if index < 3 { Spacer() }
                        }
                    }
                    .padding(.horizontal, 22)
                    .padding(.vertical, 14)
                    .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 32, style: .continuous))
                    .padding(.horizontal, 20)
                    .padding(.bottom, 84)
                }
            }
        }
        .ignoresSafeArea()
    }

    private func appIcon(_ icon: (Color, Color, String), size: CGFloat?) -> some View {
        RoundedRectangle(cornerRadius: size == nil ? 16 : 14, style: .continuous)
            .fill(LinearGradient(colors: [icon.0, icon.1], startPoint: .top, endPoint: .bottom))
            .aspectRatio(1, contentMode: .fit)
            .frame(width: size)
            .overlay {
                Image(systemName: icon.2)
                    .font(.system(size: size == nil ? 22 : 24, weight: .semibold))
                    .foregroundStyle(.white.opacity(0.95))
            }
            .shadow(color: .black.opacity(0.18), radius: 6, y: 3)
    }
}
