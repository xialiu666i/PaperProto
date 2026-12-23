import SwiftUI
import UIKit

/// 设置页（参考 macOS 版 pap.er 的设置结构：随机壁纸 / 壁纸库 / 自动换壁纸 / 关于）
struct SettingsView: View {
    @EnvironmentObject private var settings: SettingsStore
    @EnvironmentObject private var library: LibraryStore
    @StateObject private var cache = CacheLibraryStore.shared

    @State private var showGuide = false
    @State private var showClearFavorites = false
    @State private var cacheSizeText = "…"
    @State private var isClearingCache = false
    @State private var shareItem: ShareItem?
    @State private var copiedToast = false
    @State private var showCachedImages = false
    @State private var path = NavigationPath()

    private struct ShareItem: Identifiable {
        let id = UUID()
        let url: URL
    }

    var body: some View {
        NavigationStack(path: $path) {
            ScrollView {
                VStack(spacing: 16) {
                    randomCard
                    autoCard
                    libraryCard
                    aboutCard
                }
                .padding(.horizontal, 16)
                .padding(.top, 4)
                .padding(.bottom, 24)
            }
            .background(Color.black.ignoresSafeArea())
            .navigationTitle("设置")
            .navigationBarTitleDisplayMode(.large)
            .navigationDestination(for: PaperPhoto.self) { photo in
                WallpaperDetailView(photo: photo)
            }
            .navigationDestination(isPresented: $showCachedImages) {
                CachedImagesView()
            }
            .onAppear {
                // 调试用：PAPER_DEMO=cached 直接进入「已缓存图片」页面；cachedetail 再自动点开第一张
                let demo = ProcessInfo.processInfo.environment["PAPER_DEMO"]
                if demo == "cached" || demo == "cachedetail" {
                    showCachedImages = true
                }
                if demo == "cachedetail" {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) {
                        if let first = CacheLibraryStore.shared.photos.first {
                            path.append(first)
                        }
                    }
                }
            }
            .sheet(isPresented: $showGuide) {
                SetWallpaperGuide(saveState: .idle, onSave: {}, showsManualSteps: false)
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
            }
            .sheet(item: $shareItem) { item in
                ActivityView(items: [item.url])
                    .presentationDetents([.medium, .large])
                    .presentationDragIndicator(.visible)
            }
            .confirmationDialog("清空所有收藏？", isPresented: $showClearFavorites, titleVisibility: .visible) {
                Button("清空收藏", role: .destructive) { library.clearAll() }
                Button("取消", role: .cancel) {}
            } message: {
                Text("收藏的壁纸列表会被清空，已保存到相册的图片不受影响。")
            }
            .task { await refreshCacheSize() }
            .overlay(alignment: .bottom) {
                if copiedToast {
                    Text("已复制触发时间表")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                        .background(.black.opacity(0.82), in: Capsule())
                        .padding(.bottom, 90)
                        .transition(.opacity)
                }
            }
        }
    }

    // MARK: - 随机壁纸

    private var randomCard: some View {
        card("随机壁纸") {
            VStack(alignment: .leading, spacing: 8) {
                Text("随机来源")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white.opacity(0.85))
                HStack(spacing: 4) {
                    ForEach(SettingsStore.RandomSource.allCases) { item in
                        Button {
                            Haptics.tap()
                            settings.randomSource = item
                        } label: {
                            Text(item.title)
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(settings.randomSource == item ? Color.black : Color.white.opacity(0.85))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background {
                                    if settings.randomSource == item {
                                        Capsule().fill(Color.white)
                                    }
                                }
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(4)
                .background(.black.opacity(0.3), in: Capsule())
                .overlay {
                    Capsule().strokeBorder(.white.opacity(0.1), lineWidth: 1)
                }
            }

            Text("「pap.er 自动换壁纸」快捷指令和壁纸页右上角的「随机」按钮都按这里的「随机来源」取图；快捷指令是否只挑竖屏由下面「自动换壁纸」里的「仅竖屏」开关控制，壁纸页随机则跟随首页的「仅竖屏」开关。")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.4))
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: - 自动换壁纸

    private var autoCard: some View {
        card("自动换壁纸") {
            Toggle(isOn: $settings.randomPortraitOnly) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("仅竖屏")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.white)
                    Text("「pap.er 自动换壁纸」快捷指令只挑竖屏壁纸（关闭则不限方向）")
                        .font(.system(size: 12))
                        .foregroundStyle(.white.opacity(0.5))
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .toggleStyle(PaperToggleStyle())

            divider

            VStack(alignment: .leading, spacing: 8) {
                Text("更换间隔")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white.opacity(0.85))
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(SettingsStore.intervalOptions, id: \.self) { hours in
                            Button {
                                Haptics.tap()
                                settings.changeIntervalHours = hours
                            } label: {
                                Text(hours == 24 ? "每 24 小时" : "每 \(hours) 小时")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(settings.changeIntervalHours == hours ? Color.black : Color.white.opacity(0.85))
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 8)
                                    .background {
                                        if settings.changeIntervalHours == hours {
                                            Capsule().fill(Color.white)
                                        } else {
                                            Capsule().fill(.white.opacity(0.1))
                                        }
                                    }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }

            divider

            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("触发时间表")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.white)
                    Spacer()
                    Button {
                        UIPasteboard.general.string = settings.triggerTimesText
                        Haptics.success()
                        withAnimation(.easeOut(duration: 0.2)) { copiedToast = true }
                        DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) {
                            withAnimation(.easeIn(duration: 0.25)) { copiedToast = false }
                        }
                    } label: {
                        Text("复制")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(.white.opacity(0.14), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                Text("每天 \(settings.triggerTimes.count) 次：\(settings.triggerTimesText)")
                    .font(.system(size: 13, design: .monospaced))
                    .foregroundStyle(.white.opacity(0.75))
                    .fixedSize(horizontal: false, vertical: true)
                Text("按这个间隔换壁纸，需要把下面的时间点加成快捷指令的「特定时间」触发条件。")
                    .font(.system(size: 12))
                    .foregroundStyle(.white.opacity(0.45))
                    .fixedSize(horizontal: false, vertical: true)
            }

            divider

            VStack(alignment: .leading, spacing: 10) {
                Button {
                    addShortcut()
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "plus.square.on.square")
                        Text("一键添加「pap.er 自动换壁纸」快捷指令")
                            .font(.system(size: 14, weight: .semibold))
                    }
                    .foregroundStyle(.black)
                    .frame(maxWidth: .infinity)
                    .frame(height: 42)
                    .background(Color.white, in: Capsule())
                }
                .buttonStyle(.plain)

                Button {
                    Haptics.tap()
                    showGuide = true
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "questionmark.circle")
                        Text("配置说明（导入后怎么加定时触发）")
                            .font(.system(size: 13, weight: .semibold))
                    }
                    .foregroundStyle(.white)
                    .frame(maxWidth: .infinity)
                    .frame(height: 38)
                    .background(.white.opacity(0.14), in: Capsule())
                }
                .buttonStyle(.plain)
            }

            Text("iOS 不允许 App 自己创建定时任务或直接改壁纸：点上面的按钮会把已内置的快捷指令（随机竖屏壁纸 → 设置壁纸）交给「快捷指令」App 导入；导入后给它加上时间表里的「特定时间」触发并关闭「运行前确认」，之后到点就会在后台自动换壁纸，息屏也会运行，不需要再打开 App。")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.45))
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: - 壁纸库

    private var libraryCard: some View {
        card("壁纸库") {
            HStack {
                Text("我的收藏")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white)
                Spacer()
                Text("\(library.favorites.count) 张")
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(0.55))
            }

            divider

            NavigationLink {
                CachedImagesView()
            } label: {
                HStack {
                    Text("已缓存图片")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.white)
                    Spacer()
                    Text("\(cache.photos.count) 张")
                        .font(.system(size: 13))
                        .foregroundStyle(.white.opacity(0.55))
                    Image(systemName: "chevron.right")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.white.opacity(0.35))
                }
            }
            .buttonStyle(.plain)

            divider

            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("图片缓存")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.white)
                    Text("缩略图与原图的本地缓存，清掉不影响收藏")
                        .font(.system(size: 12))
                        .foregroundStyle(.white.opacity(0.5))
                }
                Spacer(minLength: 4)
                Text(cacheSizeText)
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(0.55))
                Button {
                    Task { await clearCache() }
                } label: {
                    Text(isClearingCache ? "清理中…" : "清除")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.black)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(Color.white, in: Capsule())
                }
                .buttonStyle(.plain)
                .disabled(isClearingCache)
            }

            divider

            Button {
                Haptics.tap()
                showClearFavorites = true
            } label: {
                HStack {
                    Text("清空收藏")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.red.opacity(0.9))
                    Spacer()
                }
            }
            .buttonStyle(.plain)
            .disabled(library.favorites.isEmpty)
            .opacity(library.favorites.isEmpty ? 0.4 : 1)
        }
    }

    // MARK: - 关于

    private var aboutCard: some View {
        card("关于") {
            HStack {
                Text("版本")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white)
                Spacer()
                Text(appVersion)
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(0.55))
            }

            divider

            VStack(alignment: .leading, spacing: 4) {
                Text("数据来源")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white)
                Text("pap.er 公开只读接口（原型仅个人自用）；上架需替换为自有或已授权的内容源。")
                    .font(.system(size: 12))
                    .foregroundStyle(.white.opacity(0.5))
                    .fixedSize(horizontal: false, vertical: true)
            }

            divider

            VStack(alignment: .leading, spacing: 4) {
                Text("服务线路")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white)
                Text("主 api.paperapp.net · 备 paper.nsns.in（主线路失败时自动切换）")
                    .font(.system(size: 12))
                    .foregroundStyle(.white.opacity(0.5))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    // MARK: - 组件

    private func card<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.white.opacity(0.5))
                .padding(.leading, 4)
            VStack(alignment: .leading, spacing: 14) {
                content()
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        }
    }

    private var divider: some View {
        Rectangle()
            .fill(.white.opacity(0.08))
            .frame(height: 1)
    }

    private var appVersion: String {
        let info = Bundle.main.infoDictionary
        let short = info?["CFBundleShortVersionString"] as? String ?? "—"
        let build = info?["CFBundleVersion"] as? String ?? "—"
        return "\(short) (\(build))"
    }

    // MARK: - 操作

    /// 把内置的已签名「pap.er 自动换壁纸」快捷指令通过分享面板交给「快捷指令」App 导入
    private func addShortcut() {
        Haptics.tap()
        guard let src = Bundle.main.url(forResource: "pap.er-auto", withExtension: "shortcut") else {
            return
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("paper-shortcut", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dst = dir.appendingPathComponent("pap.er 自动换壁纸.shortcut")
        try? FileManager.default.removeItem(at: dst)
        do {
            try FileManager.default.copyItem(at: src, to: dst)
            shareItem = ShareItem(url: dst)
        } catch {
            shareItem = ShareItem(url: src)
        }
    }

    private func refreshCacheSize() async {
        let bytes = await Task.detached(priority: .utility) {
            ImageLoader.shared.diskCacheSize()
        }.value
        cacheSizeText = ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
    }

    private func clearCache() async {
        guard !isClearingCache else { return }
        isClearingCache = true
        await Task.detached(priority: .utility) {
            ImageLoader.shared.clearCaches()
        }.value
        cache.clear()
        await refreshCacheSize()
        isClearingCache = false
        Haptics.success()
    }
}

/// 系统分享面板（用于把 .shortcut 文件交给「快捷指令」App）
struct ActivityView: UIViewControllerRepresentable {
    let items: [Any]
    var onComplete: ((Bool) -> Void)? = nil

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: items, applicationActivities: nil)
        controller.completionWithItemsHandler = { _, completed, _, _ in
            guard let onComplete else { return }
            DispatchQueue.main.async { onComplete(completed) }
        }
        return controller
    }

    func updateUIViewController(_ uiViewController: UIActivityViewController, context: Context) {}
}
