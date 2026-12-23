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
                        Text("配置说明（图文步骤）")
                            .font(.system(size: 13, weight: .semibold))
                    }
                    .foregroundStyle(.white)
                    .frame(maxWidth: .infinity)
                    .frame(height: 38)
                    .background(.white.opacity(0.14), in: Capsule())
                }
                .buttonStyle(.plain)
            }

            divider

            VStack(alignment: .leading, spacing: 10) {
                Text("怎么让它定时自动换")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.white.opacity(0.85))
                autoGuideStep(number: "1", text: "点上面「一键添加」把「pap.er 自动换壁纸」导入快捷指令 App（只需一次，已导入可跳过）")
                autoGuideStep(number: "2", text: "打开「快捷指令」App → 点开「pap.er 自动换壁纸」→ 添加触发条件 → 选「特定时间」，时间自己定、重复选「每天」；想一天换几次就多加几条（比如每 3 小时加 8 条）")
                autoGuideStep(number: "3", text: "确认「运行前确认」已关闭（立即运行），并在 ⓘ → 隐私 里打开「锁定时允许运行」")
                autoGuideStep(number: "4", text: "之后到点会在后台自动随机换壁纸，息屏/锁屏也会运行，不用打开 App（手机需开机；重启后要先解锁一次）")
            }

            Text("iOS 不允许 App 自己创建定时任务或直接改壁纸，所以「导入快捷指令」和「添加时间触发」需要你各点一次；加好触发之后就是全自动。快捷指令文件里只能放动作，时间触发没法由 App 预置。")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.45))
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func autoGuideStep(number: String, text: String) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Text(number)
                .font(.system(size: 11, weight: .bold, design: .rounded))
                .foregroundStyle(.black)
                .frame(width: 20, height: 20)
                .background(Color.white, in: Circle())
            Text(text)
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.7))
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
