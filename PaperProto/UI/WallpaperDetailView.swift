import SwiftUI
import Photos
import UIKit

enum WallpaperSaveState: Equatable {
    case idle
    case saving
    case saved
    case failed(String)
}

struct WallpaperDetailView: View {
    @Environment(\.wallpaperPalette) private var palette
    let photo: PaperPhoto
    var isModal: Bool = false

    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var library: LibraryStore
    @EnvironmentObject private var settings: SettingsStore

    @State private var mode: PreviewMode
    @State private var focusing=false
    @State private var focus:Double = 0.5
    @State private var dragStart: Double?
    @State private var foreground: UIImage?
    @State private var segmenting = false
    @State private var previewError: String?
    @State private var controlsHidden = false
    @State private var activeSheet: ActiveSheet?
    @State private var saveState: WallpaperSaveState = .idle
    @State private var saveError: String?
    @State private var showSavedToast = false
    // 系统按名称运行快捷指令。只有旧版导入记录时，首次使用引导导入当前版本。
    @AppStorage("paper.shortcut.lanyuSetImported") private var setShortcutImported = false
    private let shortcutName = "岚屿 一键设壁纸"

    enum PreviewMode: String, CaseIterable, Identifiable {
        case original = "原图"
        case lock = "锁屏"
        case home = "桌面"

        var id: String { rawValue }
    }

    private enum ActiveSheet: Identifiable {
        case guide
        case oneTap
        case shareShortcut(URL)

        var id: String {
            switch self {
            case .guide: return "guide"
            case .oneTap: return "oneTap"
            case .shareShortcut(let url): return "share-\(url.absoluteString)"
            }
        }
    }

    init(photo: PaperPhoto, isModal: Bool = false, initialMode: PreviewMode = .original) {
        self.photo = photo
        self.isModal = isModal
        _mode = State(initialValue: initialMode)
        _focus = State(initialValue:UserDefaults.standard.object(forKey:"crop."+photo.id) as? Double ?? 0.5)
    }

    var body: some View {
        ZStack {
            Lanyu.canvas.ignoresSafeArea()

            // 锁屏前景和壁纸沿用同一焦点，拖动构图时保持对齐。
            GeometryReader { proxy in
                RemoteImage(url: photo.fullURL ?? photo.previewURL,
                            contentMode: mode == .original ? .fit : .fill, onLoaded: recordCached) {
                    Color(hex: photo.color) ?? Color(white: 0.08)
                }
                .frame(width: proxy.size.width, height: proxy.size.height)
                .offset(mode == .original ? .zero : previewOffset(proxy.size))
                .frame(width:proxy.size.width,height:proxy.size.height)
                .clipped()
                .overlay {
                    if mode != .original {
                        LinearGradient(stops: [.init(color: .black.opacity(0.34), location: 0),
                                               .init(color: .clear, location: 0.38)],
                                       startPoint: .top, endPoint: .bottom)
                    }
                }
            }
            .ignoresSafeArea()

            if mode != .original {
                GeometryReader { proxy in
                    Color.clear.contentShape(Rectangle())
                        .onTapGesture { withAnimation(.easeInOut(duration: 0.2)) { controlsHidden.toggle() } }
                        .gesture(panWallpaper(size: proxy.size))
                        .accessibilityLabel(controlsHidden ? "显示预览切换栏" : "隐藏预览切换栏")
                        .accessibilityAddTraits(.isButton)
                }.ignoresSafeArea()
            }

            switch mode {
            case .original:
                VStack(spacing: 0) {
                    topBar
                    Spacer(minLength: 0)
                    bottomArea
                }
                .padding(.horizontal, 16)
            case .lock:
                LockScreenPreview { previewControls }
                    .overlay {
                        if let foreground {
                            GeometryReader { proxy in
                                Image(uiImage: foreground).resizable().scaledToFill()
                                    .frame(width: proxy.size.width, height: proxy.size.height)
                                    .offset(previewOffset(proxy.size))
                                    .frame(width: proxy.size.width, height: proxy.size.height)
                                    .clipped()
                            }
                            .ignoresSafeArea()
                            // 只遮挡时钟下沿，保留日期、时间主体和系统按钮的可读性。
                            .mask(LinearGradient(stops: [
                                .init(color: .clear, location: 0.16), .init(color: .black, location: 0.21),
                                .init(color: .black, location: 0.32), .init(color: .clear, location: 0.42)
                            ], startPoint: .top, endPoint: .bottom))
                            .allowsHitTesting(false).accessibilityHidden(true)
                        }
                    }
            case .home:
                HomeScreenPreview(controlsHidden: controlsHidden) { previewControls }
            }

            if showSavedToast {
                savedToast
            }
        }
        .statusBarHidden(mode == .lock)
        .onChange(of: mode) { _, newMode in
            print("[岚屿] 壁纸预览切换到\(newMode.rawValue)")
        }
        .toolbar(.hidden, for: .navigationBar)
        .toolbar(.hidden, for: .tabBar)
        .onAppear {
            // 调试用：PAPER_DEMO=guide 展开「设为壁纸」说明页；PAPER_DEMO=onetap 展开一键设壁纸引导
            let demo = ProcessInfo.processInfo.environment["PAPER_DEMO"]
            if demo == "guide" {
                activeSheet = .guide
            } else if demo == "onetap" {
                activeSheet = .oneTap
            }
        }
        .sheet(item: $activeSheet) { sheet in
            switch sheet {
            case .guide:
                SetWallpaperGuide(saveState: saveState, onSave: { Task { await saveToPhotos() } })
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
            case .oneTap:
                OneTapWallpaperSheet(
                    onImport: { importSetWallpaperShortcut() },
                    onRun: {
                        setShortcutImported = true
                        activeSheet = nil
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
                            runSetWallpaperShortcut()
                        }
                    },
                    onManualGuide: { activeSheet = .guide }
                )
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
            case .shareShortcut(let url):
                ActivityView(items: [url], onComplete: { completed in
                    if completed {
                        setShortcutImported = true
                    }
                })
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
            }
        }
        .alert(
            "保存失败",
            isPresented: Binding(
                get: { saveError != nil },
                set: { if !$0 { saveError = nil } }
            )
        ) {
            Button("好", role: .cancel) {}
        } message: {
            Text(saveError ?? "")
        }
    }

    // MARK: - 壁纸内容

    private func previewOffset(_ size: CGSize) -> CGSize {
        CGSize(width: (0.5 - focus) * max(0, size.height * photo.aspectRatio - size.width),
               height: (0.5 - focus) * max(0, size.width / photo.aspectRatio - size.height))
    }

    private func panWallpaper(size: CGSize) -> some Gesture {
        DragGesture(minimumDistance: 5)
            .onChanged { value in
                let x = size.height * photo.aspectRatio - size.width
                let y = size.width / photo.aspectRatio - size.height
                guard max(x, y) > 1 else { return }
                let start = dragStart ?? focus
                dragStart = start
                let travel = x > y ? value.translation.width : value.translation.height
                focus = min(1, max(0, start - travel / max(x, y)))
            }
            .onEnded { _ in
                dragStart = nil
                UserDefaults.standard.set(focus, forKey: "crop." + photo.id)
            }
    }

    private func toggleDepth() {
        previewError = nil
        if foreground != nil { foreground = nil; return }
        segmenting = true
        Task {
            defer { segmenting = false }
            do { foreground = try await SmartCrop.foreground(photo) }
            catch {
                previewError = "未识别到独立前景"
                print("[岚屿] 锁屏前景分割失败 \((error as NSError).code)")
            }
        }
    }

    private var previewControls: some View {
        VStack(spacing: 8) {
            if let previewError { Text(previewError).font(.caption).foregroundStyle(.white) }
            HStack(spacing: 6) {
                Button {
                    previewError = nil
                    focusing=true
                    Task {
                        defer {focusing=false}
                        do {
                            focus=try await SmartCrop.focus(photo,size:displayPixels())
                            UserDefaults.standard.set(focus,forKey:"crop."+photo.id)
                        } catch {previewError="无法识别主体，请手动拖动"}
                    }
                } label: {
                    if focusing { ProgressView() }
                    else { Image(systemName:"viewfinder").padding(10).background(.ultraThinMaterial,in:Circle()) }
                }.disabled(focusing).accessibilityLabel("识别主体")
                Slider(value: $focus, in: 0...1, onEditingChanged: { editing in
                    if !editing { UserDefaults.standard.set(focus, forKey: "crop." + photo.id) }
                }).padding(.horizontal, 10).background(.ultraThinMaterial, in: Capsule())
                    .accessibilityLabel("预览裁剪位置")
            }
            HStack(spacing: 8) {
                if mode == .lock {
                    Button(action: toggleDepth) {
                        if segmenting { ProgressView() }
                        else { Text(foreground == nil ? "景深预览" : "关闭景深") }
                    }.disabled(segmenting)
                }
                Button("保存裁剪版") { Task { await saveToPhotos(saveCrop: true) } }
            }
            .font(.caption.bold()).buttonStyle(.bordered).tint(.white)
            .padding(3).glassEffect(.clear.tint(.black.opacity(0.4)), in: Capsule())
            modePicker
        }
            .opacity(controlsHidden ? 0 : 1)
            .allowsHitTesting(!controlsHidden)
            .accessibilityHidden(controlsHidden)
    }

    /// 原图加载成功（已写入本地缓存）后记入「已缓存图片」
    private func recordCached() {
        CacheLibraryStore.shared.record(photo)
    }

    // MARK: - 顶栏

    private var topBar: some View {
        HStack(spacing: 10) {
            GlassIconButton(systemName: isModal ? "xmark" : "chevron.left") {
                dismiss()
            }
            .accessibilityLabel("返回")

            Spacer()

            Menu { LibraryOptions(photo:photo) } label: { GlassIconLabel(systemName:"ellipsis") }
            if let link = photo.linkURL {
                ShareLink(item: link) {
                    GlassIconLabel(systemName: "square.and.arrow.up")
                }
                .accessibilityLabel("分享原图链接")
            }

            GlassIconButton(
                systemName: library.isFavorite(photo) ? "heart.fill" : "heart",
                active: library.isFavorite(photo)
            ) {
                library.toggleFavorite(photo)
            }
            .accessibilityLabel(library.isFavorite(photo) ? "取消收藏" : "收藏")
        }
        .padding(.top, 8)
    }

    // MARK: - 底部操作区

    private var bottomArea: some View {
        VStack(spacing: 14) {
            infoRow
            modePicker
            actionRow
        }
        .padding(16)
        .background(Lanyu.surface.opacity(0.94), in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 28, style: .continuous)
                .strokeBorder(.primary.opacity(0.1), lineWidth: 1)
        }
        .padding(.bottom, 8)
    }

    private var infoRow: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 3) {
                Text(photo.titleText)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                if let creator = photo.creator, !creator.isEmpty, photo.titleText != creator {
                    Text(creator)
                        .font(.caption)
                        .foregroundStyle(Lanyu.muted)
                        .lineLimit(1)
                } else if !photo.titleText.contains(photo.galleryName) {
                    Text(photo.galleryName).font(.caption).foregroundStyle(Lanyu.muted)
                }
            }
            Spacer(minLength: 8)
            HStack(spacing: 6) {
                if let tier = photo.resolutionTier {
                    ResolutionBadge(tier: tier)
                }
                if let resolution = photo.resolutionText {
                    let size=displayPixels()
                    Text("\(resolution) · \(Int(photo.retention(Int(size.width),Int(size.height))*100))%")
                        .font(.system(size: 11, weight: .medium, design: .monospaced))
                        .foregroundStyle(Lanyu.muted)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(.primary.opacity(0.08), in: Capsule())
                }
            }
        }
    }

    private var modePicker: some View {
        HStack(spacing: 4) {
            ForEach(PreviewMode.allCases) { item in
                Button {
                    Haptics.tap()
                    withAnimation(.snappy(duration: 0.28)) { mode = item }
                } label: {
                    Text(item.rawValue)
                        .font(.system(size: 13, weight: .semibold))
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                        .foregroundStyle(mode == item ? Color.black : Color.white.opacity(0.85))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .background {
                            if mode == item {
                                Capsule().fill(mode == .original ? palette.fill : Color.white)
                            }
                        }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(4)
        .glassEffect(.clear.tint(.black.opacity(0.52)), in: Capsule())
    }

    private var actionRow: some View {
        HStack(spacing: 10) {
            Button {
                Task { await saveToPhotos() }
            } label: {
                Group {
                    if saveState == .saving {
                        ProgressView()
                    } else {
                        Image(systemName: saveButtonIcon)
                    }
                }
                .frame(width: 48, height: 48)
                .background(.primary.opacity(0.10), in: Circle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(.primary)
            .disabled(saveState == .saving)
            .accessibilityLabel(saveButtonTitle)

            Button(action: handleSetWallpaperTap) {
                Label("设为壁纸", systemImage: "iphone")
                    .font(.headline)
                    .foregroundStyle(.black)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .background(palette.fill, in: Capsule())
            }
            .buttonStyle(.plain)
        }
    }

    // MARK: - 快捷指令一键设为壁纸

    private func handleSetWallpaperTap() {
        Haptics.tap()
        if photo.id.hasPrefix("local-") {
            activeSheet = .guide
        } else if setShortcutImported {
            runSetWallpaperShortcut()
        } else {
            activeSheet = .oneTap
        }
    }

    /// 把内置的「岚屿 一键设壁纸」快捷指令复制到临时目录并弹出分享面板导入
    private func importSetWallpaperShortcut() {
        guard let src = Bundle.main.url(forResource: "lanyu-set", withExtension: "shortcut") else {
            print("[岚屿] 缺少一键设壁纸快捷指令")
            return
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("paper-shortcut", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dst = dir.appendingPathComponent("\(shortcutName).shortcut")
        try? FileManager.default.removeItem(at: dst)
        let url: URL
        do {
            try FileManager.default.copyItem(at: src, to: dst)
            url = dst
        } catch {
            print("[岚屿] 快捷指令复制失败，改用内置文件：\(error)")
            url = src
        }
        activeSheet = .shareShortcut(url)
    }

    /// 通过成功回调区分“已打开快捷指令”和“已完成设壁纸”。
    private func runSetWallpaperShortcut() {
        guard let url = photo.fullURL ?? photo.previewURL else { return }
        let request = UUID().uuidString
        let cancel = "lanyu-wallpaper://cancel/\(request)"
        var components = URLComponents(string: "shortcuts://x-callback-url/run-shortcut")
        components?.queryItems = [
            URLQueryItem(name: "name", value: shortcutName),
            URLQueryItem(name: "input", value: "text"),
            URLQueryItem(name: "text", value: url.absoluteString),
            URLQueryItem(name: "x-success", value: "lanyu-wallpaper://applied/\(request)"),
            URLQueryItem(name: "x-cancel", value: cancel),
            URLQueryItem(name: "x-error", value: cancel)
        ]
        if let runURL = components?.url {
            settings.rememberWallpaper(url, request: request, photo: photo)
            print("[岚屿] 启动一键设壁纸")
            UIApplication.shared.open(runURL) { opened in
                if !opened {
                    print("[岚屿] 系统未能打开快捷指令")
                    if let callback = URL(string: cancel) {
                        Task { await settings.finishWallpaper(callback) }
                    }
                    activeSheet = .oneTap
                }
            }
        }
    }

    private var saveButtonTitle: String {
        switch saveState {
        case .idle: return "保存到相册"
        case .saving: return "保存中…"
        case .saved: return "已保存到相册"
        case .failed: return "保存失败，重试"
        }
    }

    private var saveButtonIcon: String {
        switch saveState {
        case .idle, .saving: return "arrow.down.to.line"
        case .saved: return "checkmark"
        case .failed: return "exclamationmark.triangle"
        }
    }

    private var savedToast: some View {
        VStack {
            Spacer()
            HStack(spacing: 8) {
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(.green)
                Text("已保存到相册，可在「设置 → 墙纸」中选用")
                    .font(.system(size: 13, weight: .medium))
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(.black.opacity(0.78), in: Capsule())
            .padding(.bottom, 140)
        }
        .transition(.opacity)
    }

    // MARK: - 保存到相册

    @MainActor
    private func saveToPhotos(saveCrop:Bool=false) async {
        guard saveState != .saving else { return }
        saveState = .saving
        var tempFile: URL?
        do {
            guard let url = photo.fullURL ?? photo.previewURL else {
                throw PaperAPIError.invalidURL
            }
            let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
            guard status == .authorized || status == .limited else {
                saveState = .failed("没有相册写入权限")
                saveError = "没有相册写入权限。请到「设置 → 隐私与安全性 → 照片」中允许本 App 添加照片。"
                Haptics.error()
                return
            }
            // 原始文件直接交给系统写相册，不在 App 内存里解码 5K/8K 大图，保存的也是原始分辨率
            var data = try await ImageLoader.shared.downloadData(for: url)
            if saveCrop {
                data=try await SmartCrop.render(data,size:displayPixels(),focus:focus)
            }
            let ext = saveCrop || url.pathExtension.isEmpty ? "jpg" : url.pathExtension
            let file = FileManager.default.temporaryDirectory
                .appendingPathComponent("岚屿-\(photo.id).\(ext)")
            try data.write(to: file, options: .atomic)
            tempFile = file
            try await PHPhotoLibrary.shared().performChanges {
                PHAssetChangeRequest.creationRequestForAssetFromImage(atFileURL: file)
            }
            saveState = .saved
            Haptics.success()
            withAnimation(.easeOut(duration: 0.2)) { showSavedToast = true }
            try? await Task.sleep(nanoseconds: 2_600_000_000)
            withAnimation(.easeIn(duration: 0.25)) { showSavedToast = false }
        } catch {
            saveState = .failed(error.localizedDescription)
            saveError = error.localizedDescription
            Haptics.error()
        }
        if let tempFile {
            try? FileManager.default.removeItem(at: tempFile)
        }
    }
}
