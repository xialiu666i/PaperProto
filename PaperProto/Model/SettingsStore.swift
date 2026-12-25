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
        }
        filter.format = autoFormat
        return filter
    }

    private enum Keys {
        static let randomSource = "paper.settings.randomSource"
        static let autoSources = "lanyu.autoSources"
        static let appearance = "lanyu.appearance"
        static let gallery = "lanyu.gallery"
        static let autoFormat = "lanyu.autoFormat"
        static let randomPortraitOnly = "paper.settings.randomPortraitOnly"
        static let homePortraitOnly = "paper.settings.homePortraitOnly"
    }

    private init() {
        let defaults = UserDefaults.standard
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
