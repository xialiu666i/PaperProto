import SwiftUI

/// 发现页的方向筛选同时控制瀑布流与随机预览。
struct HomeView: View {
    @Environment(\.wallpaperPalette) private var palette
    @EnvironmentObject private var settings: SettingsStore
    @StateObject private var viewModel = FeedViewModel()
    @State private var showFilters = false
    @State private var showSources = false
    @State private var randomPhoto: PaperPhoto?
    @State private var isRandomLoading = false
    @State private var randomError: String?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 0) {
                    header
                    FeedGridView(viewModel: viewModel)
                }
            }
            .background(Lanyu.canvas.ignoresSafeArea())
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(for: PaperPhoto.self) { photo in
                WallpaperDetailView(photo: photo)
            }
            .sheet(isPresented:$showFilters) { DiscoverFilters(selection:settings.gallery) }
            .task(id: settings.gallery) {
                await viewModel.load(settings.gallery)
                // 调试用：PAPER_DEMO=refresh 启动后自动触发两次下拉刷新逻辑
                if ProcessInfo.processInfo.environment["PAPER_DEMO"] == "refresh" {
                    await viewModel.refresh()
                    await viewModel.refresh()
                }
            }
            .refreshable {
                // SwiftUI 的 refreshable 任务会在视图因状态更新重绘时被取消（连带取消网络请求），
                // 用独立 Task 跑刷新并 await 它的结果，避免请求被取消
                await Task { await viewModel.refresh() }.value
            }
            .sheet(isPresented: $showSources) {
                SourcePicker(selection: settings.gallery.sources)
                    .presentationDetents([.large])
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

    private var header: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                BrandLabel().fixedSize()
                Spacer()
                Button { showFilters = true } label: {
                    Image(systemName:"magnifyingglass").padding(10).background(Lanyu.surface,in:Circle())
                }.accessibilityLabel("搜索与筛选")
                Button(action: openRandom) {
                    Label("随机一张", systemImage: "shuffle")
                        .font(.subheadline.bold())
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                        .opacity(isRandomLoading ? 0 : 1)
                        .overlay {
                            if isRandomLoading { ProgressView().tint(.black) }
                        }
                        .padding(.horizontal, 16)
                        .frame(minHeight: 44)
                        .foregroundStyle(.black)
                        .background(palette.fill, in: Capsule())
                }
                .disabled(isRandomLoading)
                .accessibilityLabel("随机一张壁纸")
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(GalleryTopic.allCases, id: \.self) { topic in
                        let selected = settings.gallery.topic == topic
                        Button {
                            Haptics.tap()
                            settings.gallery.keyword = nil
                            settings.gallery.tint = nil
                            settings.gallery.topic = topic
                        } label: {
                            Text(topic.rawValue)
                                .font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 16)
                                .frame(minHeight: 38)
                                .foregroundStyle(selected ? Color.black : Color.primary)
                                .background(selected ? palette.fill : Lanyu.surface, in: Capsule())
                        }
                        .accessibilityAddTraits(selected ? .isSelected : [])
                    }
                }
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 14) {
                    Button {
                        showSources = true
                    } label: {
                        let count = settings.gallery.activeSources.count
                        Label(count == 1 ? "选择图库" : "混搭 · \(count)", systemImage: "square.stack")
                    }
                    .accessibilityLabel("选择混搭图库")
                    Menu {
                        Picker("图片比例", selection: $settings.gallery.format) {
                            ForEach(WallpaperFormat.allCases, id: \.self) { format in
                                Text(format.rawValue).tag(format)
                            }
                        }
                    } label: {
                        Label(settings.gallery.format.rawValue, systemImage: "aspectratio")
                    }
                    Button {
                        settings.gallery.highResolution.toggle()
                    } label: {
                        Text("4K+").foregroundStyle(settings.gallery.highResolution ? palette.tint : Lanyu.muted)
                    }
                    .accessibilityAddTraits(settings.gallery.highResolution ? .isSelected : [])
                    Button {
                        settings.gallery.latest.toggle()
                    } label: {
                        Label(settings.gallery.latest ? "最新" : "推荐", systemImage: "arrow.up.arrow.down")
                    }
                }
                .font(.subheadline.weight(.medium))
                .foregroundStyle(Lanyu.muted)
                .frame(minHeight: 36)
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 12)
        .padding(.bottom, 6)
    }

    private func openRandom() {
        guard !isRandomLoading else { return }
        isRandomLoading = true
        let filter = settings.gallery
        let useFavorites = settings.randomSource == .favorites
        Task {
            defer { isRandomLoading = false }
            do {
                let photo = try await RandomPicker.pick(filter: filter, useFavorites: useFavorites)
                guard settings.gallery == filter else { return }
                if let photo {
                    randomPhoto = photo
                } else {
                    randomError = useFavorites ? "收藏中没有符合当前条件的壁纸" : "没有匹配的壁纸，试试调整筛选"
                }
            } catch {
                randomError = error.localizedDescription
            }
        }
    }
}

/// 栏目内容（两列瀑布流 + 翻页 + 加载/错误态）
struct FeedGridView: View {
    @Environment(\.wallpaperPalette) private var palette
    @EnvironmentObject private var settings: SettingsStore
    @EnvironmentObject private var library: LibraryStore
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
                ForEach(0..<(settings.gallery.format == .ultrawide ? 1 : 2), id: \.self) { index in
                    LazyVStack(spacing: 10) {
                        ForEach((settings.gallery.format == .ultrawide ? viewModel.photos : viewModel.columns[index]).filter { !library.blocked($0) }) { photo in
                            NavigationLink(value: photo) {
                                WallpaperCell(photo: photo, panoramic: settings.gallery.format == .ultrawide)
                            }
                            .buttonStyle(.plain)
                            .onAppear { viewModel.loadMoreIfNeeded(current: photo) }
                        }
                    }
                }
            }
            .padding(.horizontal, 16)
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
                .foregroundStyle(Lanyu.muted)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 160)
    }

    private func errorState(_ message: String) -> some View {
        VStack(spacing: 14) {
            Image(systemName: "photo.on.rectangle.angled")
                .font(.system(size: 34, weight: .medium))
                .foregroundStyle(Lanyu.muted)
            Text(message)
                .font(.subheadline)
                .foregroundStyle(Lanyu.muted)
                .multilineTextAlignment(.center)
            Button("重试") {
                Task { await viewModel.refresh() }
            }
            .buttonStyle(.borderedProminent)
            .tint(palette.fill)
            .foregroundStyle(.black)
        }
        .padding(.horizontal, 32)
        .frame(maxWidth: .infinity)
        .padding(.top, 80)
    }
}
