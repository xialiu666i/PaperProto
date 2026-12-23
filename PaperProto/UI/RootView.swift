import SwiftUI

struct RootView: View {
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
                .tabItem { Label("壁纸", systemImage: "photo.on.rectangle.angled") }
                .tag(0)

            FavoritesView()
                .tabItem { Label("收藏", systemImage: "heart") }
                .tag(1)

            SettingsView()
                .tabItem { Label("设置", systemImage: "gearshape") }
                .tag(2)
        }
        .task { await handleDemoLaunchIfNeeded() }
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
                    print("[PaperProto] intent OK filename=\(file.filename) bytes=\(file.data.count)")
                } else {
                    print("[PaperProto] intent returned nil value")
                }
            } catch {
                print("[PaperProto] intent FAILED: \(error)")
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
