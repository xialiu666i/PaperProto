import SwiftUI

struct RootView: View {
    @Environment(\.scenePhase) private var scenePhase
    @EnvironmentObject private var settings: SettingsStore
    @StateObject private var updates = AppUpdates()
    @State private var pairing:URL?
    @State private var selectedTab = 0
    @State private var demoPresentation: DemoPresentation?
    @State private var didHandleDemo = false

    /// 调试用：把「图片 + 初始预览模式」一起打包，避免闭包捕获到旧的 @State 值
    private struct DemoPresentation: Identifiable {
        let id = UUID()
        let photo: PaperPhoto
        let mode: WallpaperDetailView.PreviewMode
    }

    var body: some View {
        TabView(selection: $selectedTab) {
            HomeView()
                .tabItem { Label("发现", systemImage: "square.grid.2x2") }
                .tag(0)

            FavoritesView()
                .tabItem { Label("收藏", systemImage: "heart") }
                .tag(1)

            SettingsView()
                .environmentObject(updates)
                .tabItem { Label("设置", systemImage: "gearshape") }
                .badge(updates.available == nil ? 0 : 1)
                .tag(2)
        }
        .onReceive(NotificationCenter.default.publisher(for:.init("lanyu.openLibrary"))) { _ in
            selectedTab=1
            UserDefaults.standard.removeObject(forKey:"lanyu.openLibrary")
        }
        .sheet(isPresented: Binding(get:{pairing != nil},set:{if !$0{pairing=nil}})){
            NavigationStack {
                CloudSettings(pairing:pairing)
                    .toolbar{ Button("完成"){pairing=nil} }
            }
        }
        .onOpenURL { url in
            if url.scheme=="lanyu-wallpaper" && url.host=="pair" {
                pairing=url
            }else if url.isFileURL {
                Task {
                    let access = url.startAccessingSecurityScopedResource()
                    defer { if access { url.stopAccessingSecurityScopedResource() } }
                    do {
                        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? Int.max
                        guard size <= 64 << 20 else { throw URLError(.dataLengthExceedsMaximum) }
                        try await LibraryStore.shared.importPhoto(Data(contentsOf: url, options: .mappedIfSafe))
                    } catch { LibraryStore.shared.failure = "无法导入这张图片" }
                    selectedTab = 1
                }
            }else if url.host=="library" {selectedTab=1}
            else if url.host=="random" {
                Task {
                    if let photo=try? await RandomPicker.pick(filter:settings.gallery,useFavorites:settings.randomSource == .favorites){
                        demoPresentation=DemoPresentation(photo:photo,mode:.original)
                    }
                }
            } else {Task { await settings.finishWallpaper(url) }}
        }
        .task { await handleDemoLaunchIfNeeded() }
        .task(id: scenePhase) {
            if scenePhase == .active {
                if UserDefaults.standard.bool(forKey:"lanyu.openLibrary"){
                    selectedTab=1
                    UserDefaults.standard.removeObject(forKey:"lanyu.openLibrary")
                }
                settings.reloadWallpaperColor()
                CloudLibrary.shared.schedule()
                await updates.check()
            }
        }
        .fullScreenCover(item: $demoPresentation) { item in
            WallpaperDetailView(photo: item.photo, isModal: true, initialMode: item.mode)
        }
    }

    /// 调试用：
    /// - 环境变量 PAPER_DEMO=lock / home / original / guide：直接打开详情页并进入对应预览模式
    /// - 环境变量 PAPER_DEMO=intent：直接执行一次快捷指令动作「随机壁纸」验证逻辑
    /// - 环境变量 PAPER_DEMO=settings：切到设置页
    private func handleDemoLaunchIfNeeded() async {
        guard !didHandleDemo else { return }
        didHandleDemo = true
        let env = ProcessInfo.processInfo.environment
        let args = ProcessInfo.processInfo.arguments
        guard let demo = env["PAPER_DEMO"] ?? args.first(where: { $0.hasPrefix("--demo-detail") }) else { return }

        if demo == "intent" {
            let intent = RandomWallpaperIntent()
            do {
                let result = try await intent.perform()
                if let file = result.value {
                    print("[岚屿] intent OK filename=\(file.filename) bytes=\(file.data.count)")
                } else {
                    print("[岚屿] intent returned nil value")
                }
            } catch {
                print("[岚屿] intent FAILED: \(error)")
            }
            return
        }

        if demo == "settings" || demo == "cached" || demo == "cachedetail" {
            selectedTab = 2
            return
        }

        let mode: WallpaperDetailView.PreviewMode
        if demo.contains("lock") {
            mode = .lock
        } else if demo.contains("home") {
            mode = .home
        } else {
            mode = .original
        }
        if let photos = try? await PaperAPI.shared.randomPhotos(count: 1), let photo = photos.first {
            demoPresentation = DemoPresentation(photo: photo, mode: mode)
        }
    }
}
