import SwiftUI
import UIKit

/// 带缓存的远程图片视图：加载中显示占位色，失败显示小图标
struct RemoteImage<Placeholder: View>: View {
    let url: URL?
    var contentMode: ContentMode = .fill
    /// 图片成功加载（来自内存/磁盘缓存或网络）后回调
    var onLoaded: (() -> Void)? = nil
    @ViewBuilder var placeholder: () -> Placeholder

    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        ZStack {
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .aspectRatio(contentMode: contentMode)
                    .transition(.opacity)
            } else {
                placeholder()
                if failed {
                    Image(systemName: "photo")
                        .font(.system(size: 20, weight: .medium))
                        .foregroundStyle(.white.opacity(0.35))
                }
            }
        }
        .task(id: url) { await load() }
    }

    private func load() async {
        guard let url else { return }
        if let cached = ImageLoader.shared.memoryImage(for: url) {
            image = cached
            failed = false
            onLoaded?()
            return
        }
        do {
            let loaded = try await ImageLoader.shared.image(for: url)
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: 0.25)) {
                image = loaded
                failed = false
            }
            onLoaded?()
        } catch {
            failed = true
        }
    }
}
