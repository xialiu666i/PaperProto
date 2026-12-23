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
    let photo: PaperPhoto
    var isModal: Bool = false

    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var library: LibraryStore

    @State private var mode: PreviewMode
    @State private var activeSheet: ActiveSheet?
    @State private var saveState: WallpaperSaveState = .idle
    @State private var saveError: String?
    @State private var showSavedToast = false
    /// 是否已导入「pap.er 一键设壁纸」快捷指令（导入成功后置为 true）
    @AppStorage("paper.shortcut.setImported") private var setShortcutImported = false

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
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()

            wallpaperContent
                .ignoresSafeArea()

            VStack(spacing: 0) {
                topBar
                Spacer(minLength: 0)
                bottomArea
            }
            .padding(.horizontal, 16)

            if showSavedToast {
                savedToast
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        .toolbar(.hidden, for: .tabBar)
        .preferredColorScheme(.dark)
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
                .presentationDetents([.medium, .large])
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

    @ViewBuilder
    private var wallpaperContent: some View {
        switch mode {
        case .original:
            RemoteImage(url: photo.fullURL ?? photo.previewURL, contentMode: .fit, onLoaded: recordCached) {
                Color(hex: photo.color) ?? Color(white: 0.08)
            }
        case .lock:
            LockScreenPreview(photo: photo, onImageLoaded: recordCached)
        case .home:
            HomeScreenPreview(photo: photo, onImageLoaded: recordCached)
        }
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

    @ViewBuilder
    private var bottomArea: some View {
        if mode == .original {
            VStack(spacing: 14) {
                infoRow
                modePicker
                actionRow
            }
            .padding(16)
            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: 28, style: .continuous)
                    .strokeBorder(.white.opacity(0.08), lineWidth: 1)
            }
            .padding(.bottom, 8)
        } else {
            modePicker
                .padding(.bottom, 12)
        }
    }

    private var infoRow: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 3) {
                Text(photo.titleText)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                if let creator = photo.creator, !creator.isEmpty, photo.titleText != creator {
                    Text(creator)
                        .font(.system(size: 12))
                        .foregroundStyle(.white.opacity(0.6))
                        .lineLimit(1)
                }
            }
            Spacer(minLength: 8)
            HStack(spacing: 6) {
                if let tier = photo.resolutionTier {
                    ResolutionBadge(tier: tier)
                }
                if let resolution = photo.resolutionText {
                    Text(resolution)
                        .font(.system(size: 11, weight: .medium, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.7))
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(.white.opacity(0.08), in: Capsule())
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
                        .foregroundStyle(mode == item ? Color.black : Color.white.opacity(0.85))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .background {
                            if mode == item {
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
            Capsule().strokeBorder(.white.opacity(0.12), lineWidth: 1)
        }
    }

    private var actionRow: some View {
        HStack(spacing: 10) {
            Button {
                Task { await saveToPhotos() }
            } label: {
                HStack(spacing: 7) {
                    if saveState == .saving {
                        ProgressView()
                            .controlSize(.small)
                            .tint(.black)
                    } else {
                        Image(systemName: saveButtonIcon)
                    }
                    Text(saveButtonTitle)
                        .font(.system(size: 15, weight: .semibold))
                }
                .foregroundStyle(.black)
                .frame(maxWidth: .infinity)
                .frame(height: 48)
                .background(Color.white, in: Capsule())
            }
            .buttonStyle(.plain)
            .disabled(saveState == .saving)

            Button {
                handleSetWallpaperTap()
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "wand.and.stars")
                    Text("一键设为壁纸")
                        .font(.system(size: 15, weight: .semibold))
                }
                .foregroundStyle(.white)
                .padding(.horizontal, 14)
                .frame(height: 48)
                .background(.white.opacity(0.14), in: Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("一键设为壁纸")
        }
    }

    // MARK: - 快捷指令一键设为壁纸

    private func handleSetWallpaperTap() {
        Haptics.tap()
        if setShortcutImported {
            runSetWallpaperShortcut()
        } else {
            activeSheet = .oneTap
        }
    }

    /// 把内置的「pap.er 一键设壁纸」快捷指令复制到临时目录并弹出分享面板导入
    private func importSetWallpaperShortcut() {
        guard let src = Bundle.main.url(forResource: "pap.er-set", withExtension: "shortcut") else {
            return
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("paper-shortcut", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dst = dir.appendingPathComponent("pap.er 一键设壁纸.shortcut")
        try? FileManager.default.removeItem(at: dst)
        let url: URL
        if (try? FileManager.default.copyItem(at: src, to: dst)) != nil {
            url = dst
        } else {
            url = src
        }
        activeSheet = .shareShortcut(url)
    }

    /// 通过 shortcuts://run-shortcut 把当前这张壁纸的原图 URL 传给「pap.er 一键设壁纸」
    private func runSetWallpaperShortcut() {
        guard let url = photo.fullURL ?? photo.previewURL else { return }
        var components = URLComponents(string: "shortcuts://run-shortcut")
        components?.queryItems = [
            URLQueryItem(name: "name", value: "pap.er 一键设壁纸"),
            URLQueryItem(name: "input", value: "text"),
            URLQueryItem(name: "text", value: url.absoluteString)
        ]
        if let runURL = components?.url {
            UIApplication.shared.open(runURL)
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
    private func saveToPhotos() async {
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
            let data = try await ImageLoader.shared.downloadData(for: url)
            let ext = url.pathExtension.isEmpty ? "jpg" : url.pathExtension
            let file = FileManager.default.temporaryDirectory
                .appendingPathComponent("paper-\(photo.id).\(ext)")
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
