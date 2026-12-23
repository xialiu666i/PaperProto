import SwiftUI

/// 「壁纸」首页：单个瀑布流列表 + 顶部「仅竖屏」开关
struct HomeView: View {
    @EnvironmentObject private var settings: SettingsStore
    @StateObject private var viewModel = FeedViewModel(listName: "Discover", fallbackListID: PaperLists.discover, portraitOnly: true)
    @State private var randomPhoto: PaperPhoto?
    @State private var isRandomLoading = false
    @State private var randomError: String?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 0) {
                    portraitToggleRow
                        .padding(.horizontal, 16)
                        .padding(.top, 4)
                        .padding(.bottom, 6)
                    FeedGridView(viewModel: viewModel)
                }
            }
            .background(Color.black.ignoresSafeArea())
            .navigationTitle("壁纸")
            .navigationBarTitleDisplayMode(.large)
            .navigationDestination(for: PaperPhoto.self) { photo in
                WallpaperDetailView(photo: photo)
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(action: openRandom) {
                        if isRandomLoading {
                            ProgressView().controlSize(.small)
                        } else {
                            HStack(spacing: 5) {
                                Image(systemName: "shuffle")
                                    .font(.system(size: 12, weight: .semibold))
                                Text("随机")
                                    .font(.system(size: 14, weight: .semibold))
                            }
                        }
                    }
                    .accessibilityLabel("随机一张壁纸")
                }
            }
            .task {
                viewModel.portraitOnly = settings.homePortraitOnly
                await viewModel.loadIfNeeded()
                // 调试用：PAPER_DEMO=refresh 启动后自动触发两次下拉刷新逻辑
                if ProcessInfo.processInfo.environment["PAPER_DEMO"] == "refresh" {
                    await viewModel.refresh()
                    await viewModel.refresh()
                }
            }
            .onChange(of: settings.homePortraitOnly) { _, newValue in
                Task { await viewModel.setPortraitOnly(newValue) }
            }
            .refreshable {
                // SwiftUI 的 refreshable 任务会在视图因状态更新重绘时被取消（连带取消网络请求），
                // 用独立 Task 跑刷新并 await 它的结果，避免请求被取消
                await Task { await viewModel.refresh() }.value
            }
            .fullScreenCover(item: $randomPhoto) { photo in
                WallpaperDetailView(photo: photo, isModal: true)
            }
            .alert(
                "随机壁纸加载失败",
                isPresented: Binding(
                    get: { randomError != nil },
                    set: { if !$0 { randomError = nil } }
                )
            ) {
                Button("好", role: .cancel) {}
            } message: {
                Text(randomError ?? "")
            }
        }
    }

    private var portraitToggleRow: some View {
        HStack(spacing: 10) {
            Image(systemName: "iphone")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(.white.opacity(0.85))
            VStack(alignment: .leading, spacing: 1) {
                Text("仅竖屏")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.white)
                Text(settings.homePortraitOnly ? "只显示竖屏壁纸" : "显示全部方向的壁纸")
                    .font(.system(size: 11))
                    .foregroundStyle(.white.opacity(0.5))
            }
            Spacer(minLength: 8)
            Toggle(isOn: $settings.homePortraitOnly) { EmptyView() }
                .toggleStyle(PaperToggleStyle())
                .fixedSize()
                .accessibilityLabel("仅竖屏")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(.white.opacity(0.08), lineWidth: 1)
        }
    }

    /// App 内随机按钮：来源跟随设置页「随机来源」，是否仅竖屏跟随首页的「仅竖屏」开关
    private func openRandom() {
        guard !isRandomLoading else { return }
        isRandomLoading = true
        let portraitOnly = settings.homePortraitOnly
        let useFavorites = settings.randomSource == .favorites
        Task {
            defer { isRandomLoading = false }
            do {
                if let photo = try await RandomPicker.pick(portraitOnly: portraitOnly, useFavorites: useFavorites) {
                    randomPhoto = photo
                } else {
                    randomError = useFavorites ? "还没有收藏的壁纸，先去收藏几张吧" : "没有拿到随机壁纸，稍后再试"
                }
            } catch {
                randomError = error.localizedDescription
            }
        }
    }
}

/// 栏目内容（两列瀑布流 + 翻页 + 加载/错误态）
struct FeedGridView: View {
    @ObservedObject var viewModel: FeedViewModel

    var body: some View {
        if viewModel.photos.isEmpty {
            if let message = viewModel.errorMessage {
                errorState(message)
            } else {
                loadingState
            }
        } else {
            HStack(alignment: .top, spacing: 10) {
                ForEach(0..<2, id: \.self) { index in
                    LazyVStack(spacing: 10) {
                        ForEach(viewModel.columns[index]) { photo in
                            NavigationLink(value: photo) {
                                WallpaperCell(photo: photo)
                            }
                            .buttonStyle(.plain)
                            .onAppear { viewModel.loadMoreIfNeeded(current: photo) }
                        }
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.top, 4)

            if viewModel.isLoadingMore {
                ProgressView()
                    .padding(.vertical, 18)
            } else {
                Color.clear.frame(height: 24)
            }
        }
    }

    private var loadingState: some View {
        VStack(spacing: 14) {
            ProgressView()
            Text("正在加载壁纸…")
                .font(.footnote)
                .foregroundStyle(.white.opacity(0.55))
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 160)
    }

    private func errorState(_ message: String) -> some View {
        VStack(spacing: 14) {
            Image(systemName: "wifi.exclamationmark")
                .font(.system(size: 34, weight: .medium))
                .foregroundStyle(.white.opacity(0.5))
            Text(message)
                .font(.subheadline)
                .foregroundStyle(.white.opacity(0.7))
                .multilineTextAlignment(.center)
            Button("重试") {
                Task { await viewModel.refresh() }
            }
            .buttonStyle(.borderedProminent)
            .tint(.white)
            .foregroundStyle(.black)
        }
        .padding(.horizontal, 32)
        .frame(maxWidth: .infinity)
        .padding(.top, 140)
    }
}
