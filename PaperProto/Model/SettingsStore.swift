import SwiftUI

@MainActor
final class SettingsStore: ObservableObject {
    static let shared = SettingsStore()

    enum RandomSource: String, CaseIterable, Identifiable {
        case online
        case favorites

        var id: String { rawValue }
        var title: String { self == .online ? "在线随机" : "我的收藏" }
    }

    /// 随机来源：在线栏目 / 我的收藏
    @Published var randomSource: RandomSource {
        didSet { UserDefaults.standard.set(randomSource.rawValue, forKey: Keys.randomSource) }
    }

    @Published var gallery: GalleryFilter {
        didSet {
            if let data = try? JSONEncoder().encode(gallery) {
                UserDefaults.standard.set(data, forKey: Keys.gallery)
                UserDefaults.standard.removeObject(forKey: "paper.home.startCursor")
            }
        }
    }

    @Published var autoFormat: WallpaperFormat {
        didSet { UserDefaults.standard.set(autoFormat.rawValue, forKey: Keys.autoFormat) }
    }

    enum Appearance: String, CaseIterable {
        case system = "跟随系统"
        case light = "浅色"
        case dark = "深色"

        var scheme: ColorScheme? {
            switch self {
            case .system: return nil
            case .light: return .light
            case .dark: return .dark
            }
        }
    }

    @Published var appearance: Appearance {
        didSet {
            UserDefaults.standard.set(appearance.rawValue, forKey: Keys.appearance)
            print("[岚屿] 外观 \(appearance.rawValue)")
        }
    }

    @Published var followWallpaper: Bool {
        didSet { UserDefaults.standard.set(followWallpaper, forKey: Keys.followWallpaper) }
    }
    @Published private(set) var wallpaperRGB: Int?

    func reloadWallpaperColor() {
        let color = UserDefaults.standard.object(forKey: Keys.wallpaperRGB) as? Int
        if color != wallpaperRGB { wallpaperRGB = color }
    }

    func recordWallpaperColor(_ rgb: Int) {
        UserDefaults.standard.removeObject(forKey: Keys.pendingWallpaper)
        UserDefaults.standard.set(rgb, forKey: Keys.wallpaperRGB)
        wallpaperRGB = rgb
        print("[岚屿] 更新壁纸主题色 \(String(format: "#%06X", rgb))")
    }

    // 打开快捷指令只表示成功跳转。把取色请求与本次操作绑定，冷启动也能校验返回值。
    func rememberWallpaper(_ url: URL, request: String, photo: PaperPhoto) {
        UserDefaults.standard.set(try? JSONEncoder().encode(photo),forKey:"lanyu.pendingPhoto")
        UserDefaults.standard.set(["id": request, "url": url.absoluteString], forKey: Keys.pendingWallpaper)
    }

    func finishWallpaper(_ callback: URL) async {
        let defaults = UserDefaults.standard
        guard callback.scheme == "lanyu-wallpaper",
              let pending = defaults.dictionary(forKey: Keys.pendingWallpaper) as? [String: String],
              let id = pending["id"], callback.path == "/\(id)",
              let address = pending["url"], let url = URL(string: address) else { return }
        guard callback.host == "applied" else {
            defaults.removeObject(forKey: Keys.pendingWallpaper)
            print("[岚屿] 一键换图未完成，保留原主题色")
            return
        }
        if let bytes = defaults.data(forKey:"lanyu.pendingPhoto"), let photo = try? JSONDecoder().decode(PaperPhoto.self,from:bytes) {
            LibraryStore.shared.remember(photo)
            defaults.removeObject(forKey:"lanyu.pendingPhoto")
        }
        let color = await ImageLoader.shared.wallpaperAccent(for: url)
        // 提取期间可能又设置了其他壁纸，旧回调不能覆盖新颜色。
        guard (defaults.dictionary(forKey: Keys.pendingWallpaper)?["id"] as? String) == id else { return }
        if let color {
            recordWallpaperColor(color)
        } else {
            defaults.removeObject(forKey: Keys.pendingWallpaper)
            print("[岚屿] 取色失败，保留原主题色")
        }
    }

    /// nil 表示跟随发现页。单独选源时不沿用只支持 Wallhaven 的主题。
    @Published var autoSources: Set<GallerySource>? {
        didSet {
            UserDefaults.standard.set(autoSources?.map(\.rawValue), forKey: Keys.autoSources)
        }
    }

    var rotationFilter: GalleryFilter {
        var filter = gallery
        if let autoSources {
            filter.sources = autoSources
            filter.topic = .all
            filter.keyword = nil
            filter.tint = nil
        }
        let now=Date()
        let calendar=Calendar.current
        let hour=calendar.component(.hour,from:now)
        if randomSource == .online {
            switch UserDefaults.standard.integer(forKey:"rotation.mode") {
            case 1:
                switch hour {
                case 6..<9:filter.keyword="sunrise"
                case 9..<18:filter.keyword="minimalism"
                case 18..<21:filter.keyword="sunset"
                default:filter.keyword="night sky"
                }
            case 2:filter.keyword=calendar.isDateInWeekend(now) ? "nature":"minimalism"
            case 3:filter.keyword=UITraitCollection.current.userInterfaceStyle == .dark ? "dark":"light"
            default:break
            }
        }
        filter.format = autoFormat
        return filter
    }

    private enum Keys {
        static let randomSource = "paper.settings.randomSource"
        static let autoSources = "lanyu.autoSources"
        static let appearance = "lanyu.appearance"
        static let followWallpaper = "lanyu.followWallpaper"
        static let wallpaperRGB = "lanyu.wallpaperRGB"
        static let pendingWallpaper = "lanyu.pendingWallpaper"
        static let gallery = "lanyu.gallery"
        static let autoFormat = "lanyu.autoFormat"
        static let randomPortraitOnly = "paper.settings.randomPortraitOnly"
        static let homePortraitOnly = "paper.settings.homePortraitOnly"
    }

    private init() {
        let defaults = UserDefaults.standard
        followWallpaper = defaults.object(forKey: Keys.followWallpaper) as? Bool ?? true
        wallpaperRGB = defaults.object(forKey: Keys.wallpaperRGB) as? Int
        let raw = defaults.string(forKey: Keys.randomSource) ?? RandomSource.online.rawValue
        randomSource = RandomSource(rawValue: raw) ?? .online
        // 首次升级分别读取旧的浏览、自动更换偏好，兼容用户关闭「仅竖屏」的情况。
        func legacyFormat(_ key: String) -> WallpaperFormat {
            defaults.object(forKey: key) as? Bool == false ? .any : .portrait
        }
        appearance = defaults.string(forKey: Keys.appearance).flatMap(Appearance.init(rawValue:)) ?? .system
        let chosen = Set((defaults.stringArray(forKey: Keys.autoSources) ?? []).compactMap(GallerySource.init(rawValue:)))
        autoSources = chosen.isEmpty ? nil : chosen
        gallery = defaults.data(forKey: Keys.gallery).flatMap(GalleryFilter.saved)
            ?? GalleryFilter(format: legacyFormat(Keys.homePortraitOnly))
        autoFormat = WallpaperFormat(rawValue: defaults.string(forKey: Keys.autoFormat) ?? "")
            ?? legacyFormat(Keys.randomPortraitOnly)
    }
}
