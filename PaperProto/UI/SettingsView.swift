import SwiftUI
import UIKit

struct SettingsView: View {
    @Environment(\.wallpaperPalette) private var palette
    @EnvironmentObject private var settings: SettingsStore
    @EnvironmentObject private var library: LibraryStore
    @EnvironmentObject private var updates: AppUpdates
    @StateObject private var cache = CacheLibraryStore.shared

    @AppStorage("rotation.mode") private var smart = 0
    @AppStorage("rotation.days") private var days = 0
    @AppStorage("rotation.battery") private var savePower = false
    @AppStorage("rotation.offline") private var offline = false
    @State private var showAutoSources = false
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
                VStack(spacing: 24) {
                    card("外观", icon: "circle.lefthalf.filled") {
                        Picker("显示模式", selection: $settings.appearance) {
                            ForEach(SettingsStore.Appearance.allCases, id: \.self) { mode in
                                Text(mode.rawValue).tag(mode)
                            }
                        }
                        .pickerStyle(.segmented)
                        Toggle(isOn: $settings.followWallpaper) {
                            Label {
                                Text("主题色跟随壁纸")
                            } icon: {
                                Circle().fill(palette.fill).frame(width: 18, height: 18)
                                    .overlay(Circle().stroke(.primary.opacity(0.14)))
                            }
                        }
                        Text("跟随岚屿一键设置的壁纸或自动换图时输出的图片。")
                            .font(.footnote)
                            .foregroundStyle(Lanyu.muted)
                    }
                    NavigationLink { CloudSettings() } label: {
                        Label("云端同步",systemImage:"icloud").frame(maxWidth:.infinity,alignment:.leading)
                            .padding().background(Lanyu.surface,in:RoundedRectangle(cornerRadius:18))
                    }
                    randomCard
                    autoCard
                    libraryCard
                    aboutCard
                }
                .padding(.horizontal, 16)
                .padding(.top, 4)
                .padding(.bottom, 24)
            }
            .background(Lanyu.canvas.ignoresSafeArea())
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
            .sheet(isPresented: $showAutoSources) {
                SourcePicker(rotation: true, selection: settings.autoSources)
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
        card("随机来源", icon: "shuffle") {
            Picker("随机来源", selection: $settings.randomSource) {
                ForEach(SettingsStore.RandomSource.allCases) { item in
                    Text(item.title).tag(item)
                }
            }
            .pickerStyle(.segmented)
            Text("在线随机可以混搭多个图库。收藏随机只筛比例和清晰度。")
                .font(.footnote)
                .foregroundStyle(Lanyu.muted)
        }
    }

    // MARK: - 自动换壁纸

    private var autoCard: some View {
        card("自动换壁纸", icon: "clock.arrow.circlepath") {
            if settings.randomSource == .online {
                Button {
                    showAutoSources = true
                } label: {
                    HStack {
                        Text("轮换图库").foregroundStyle(.primary)
                        Spacer()
                        Text(settings.autoSources.map { "自选 · \($0.count)" } ?? "跟随发现页")
                        Image(systemName: "chevron.right").font(.caption)
                    }
                }
                .font(.subheadline)
                divider
            }
            Picker("轮换比例", selection: $settings.autoFormat) {
                ForEach(WallpaperFormat.allCases, id: \.self) { format in
                    Text(format.rawValue).tag(format)
                }
            }
            .font(.subheadline.weight(.medium))

            NavigationLink {PlansView()} label:{Label("我的方案",systemImage:"bookmark")}
            Picker("轮换方案",selection:$smart){
                Text("原有图库").tag(0)
                Text("晨光、极简、日落与星空").tag(1)
                Text("工作日与周末").tag(2)
                Text("跟随系统深浅色").tag(3)
                Text("按收藏偏好混搭").tag(4)
            }.onChange(of:smart){_,value in if value>0 {settings.randomSource = .online}}
            Picker("避免重复",selection:$days) {
                Text("优先选新图").tag(0)
                Text("7 天").tag(7)
                Text("30 天").tag(30)
            }
            Toggle("低电量模式暂停自动取图",isOn:$savePower)
            Toggle("离线时尝试缓存",isOn:$offline)
            Button(action: addShortcut) {
                Label("添加「岚屿 自动换壁纸」", systemImage: "plus")
                    .font(.subheadline.bold())
                    .foregroundStyle(.black)
                    .frame(maxWidth: .infinity, minHeight: 46)
                    .background(palette.fill, in: Capsule())
            }
            .buttonStyle(.plain)

            divider
            DisclosureGroup("如何定时更换？") {
                VStack(alignment: .leading, spacing: 12) {
                    autoGuideStep(number: "1", text: "轻点上方按钮，在分享面板中选择「快捷指令」并确认添加。")
                    autoGuideStep(number: "2", text: "打开「岚屿 自动换壁纸」，选好照片墙纸，再添加「特定时间」触发条件，重复选「每天」。一天换多次可添加多个时间。")
                    autoGuideStep(number: "3", text: "选择立即运行，并在详情的「隐私」中开启「锁定时允许运行」。")
                    autoGuideStep(number: "4", text: "到点后会自动更换。手机重启后，需先解锁一次。")
                }
                .padding(.top, 12)
            }
            .font(.subheadline.weight(.medium))
        }
    }

    private func autoGuideStep(number: String, text: String) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Text(number)
                .font(.system(size: 11, weight: .bold, design: .rounded))
                .foregroundStyle(.black)
                .frame(width: 20, height: 20)
                .background(palette.fill, in: Circle())
            Text(text)
                .font(.system(size: 12))
                .foregroundStyle(Lanyu.muted)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: - 壁纸库

    private var libraryCard: some View {
        card("壁纸库", icon: "photo.stack") {
            HStack {
                Text("我的收藏")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(.primary)
                Spacer()
                Text("\(library.favorites.count) 张")
                    .font(.system(size: 13))
                    .foregroundStyle(Lanyu.muted)
            }

            divider

            NavigationLink {
                CachedImagesView()
            } label: {
                HStack {
                    Text("已缓存图片")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.primary)
                    Spacer()
                    Text("\(cache.photos.count) 张")
                        .font(.system(size: 13))
                        .foregroundStyle(Lanyu.muted)
                    Image(systemName: "chevron.right")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(Lanyu.muted)
                }
            }
            .buttonStyle(.plain)

            divider

            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("图片缓存")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.primary)
                    Text("缩略图与原图的本地缓存，清掉不影响收藏")
                        .font(.system(size: 12))
                        .foregroundStyle(Lanyu.muted)
                }
                Spacer(minLength: 4)
                Text(cacheSizeText)
                    .font(.system(size: 13))
                    .foregroundStyle(Lanyu.muted)
                Button {
                    Task { await clearCache() }
                } label: {
                    Text(isClearingCache ? "清理中…" : "清除")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.black)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(palette.fill, in: Capsule())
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
        card("关于", icon: "info.circle") {
            HStack {
                BrandLabel()
                Spacer()
                Text(appVersion)
                    .font(.system(size: 13))
                    .foregroundStyle(Lanyu.muted)
            }

            divider

            HStack {
                Button {
                    Task { await updates.check(manual: true) }
                } label: {
                    Label(updates.checking ? "正在检查…" : "检查更新", systemImage: "arrow.triangle.2.circlepath")
                        .font(.subheadline.weight(.semibold))
                }
                .disabled(updates.checking)
                Spacer()
                if updates.checking {
                    ProgressView()
                } else if let version = updates.available {
                    Link("下载 \(version)", destination: URL(string: "\(AppUpdates.releases)/download/v\(version)/Lanyu-iOS-\(version)-unsigned.ipa")!)
                        .font(.subheadline.bold())
                        .foregroundStyle(.black)
                        .padding(.horizontal, 14)
                        .frame(minHeight: 36)
                        .background(palette.fill, in: Capsule())
                } else if let message = updates.message {
                    Text(message).font(.footnote).foregroundStyle(Lanyu.muted)
                }
            }
            if updates.available != nil {
                Text("下载 IPA 后，使用原来的 Apple ID 和应用标识重新签名并覆盖安装。")
                    .font(.footnote)
                    .foregroundStyle(Lanyu.muted)
            }
            Link(destination: URL(string: "\(AppUpdates.releases)/latest")!) {
                Label("查看发布页", systemImage: "arrow.up.right.square")
                    .font(.footnote.weight(.medium))
            }

            divider

            VStack(alignment: .leading, spacing: 4) {
                Text("在线图库")
                    .font(.subheadline.weight(.medium))
                Text("图片版权归原作者所有。详情页提供作者署名及作品来源。")
                    .font(.footnote)
                    .foregroundStyle(Lanyu.muted)
            }
        }
    }

    // MARK: - 组件

    private func card<Content: View>(_ title: String, icon: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Label(title, systemImage: icon)
                .font(.headline)
                .foregroundStyle(palette.tint)
                .padding(.leading, 4)
            VStack(alignment: .leading, spacing: 14) {
                content()
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Lanyu.surface, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        }
    }

    private var divider: some View {
        Rectangle()
            .fill(.primary.opacity(0.08))
            .frame(height: 1)
    }

    private var appVersion: String {
        let info = Bundle.main.infoDictionary
        let short = AppUpdates.current
        let build = info?["CFBundleVersion"] as? String ?? "—"
        return "\(short) (\(build))"
    }

    // MARK: - 操作

    /// 把内置的已签名「岚屿 自动换壁纸」快捷指令通过分享面板交给「快捷指令」App 导入
    private func addShortcut() {
        Haptics.tap()
        guard let src = Bundle.main.url(forResource: "lanyu-auto", withExtension: "shortcut") else {
            print("[岚屿] 缺少自动换壁纸快捷指令")
            return
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("paper-shortcut", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dst = dir.appendingPathComponent("岚屿 自动换壁纸.shortcut")
        try? FileManager.default.removeItem(at: dst)
        do {
            try FileManager.default.copyItem(at: src, to: dst)
            shareItem = ShareItem(url: dst)
        } catch {
            print("[岚屿] 快捷指令复制失败，改用内置文件：\(error)")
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
