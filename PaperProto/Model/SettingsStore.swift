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

    var rotationFilter: GalleryFilter {
        var filter = gallery
        filter.format = autoFormat
        return filter
    }

    private enum Keys {
        static let randomSource = "paper.settings.randomSource"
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
        gallery = defaults.data(forKey: Keys.gallery).flatMap { try? JSONDecoder().decode(GalleryFilter.self, from: $0) }
            ?? GalleryFilter(format: legacyFormat(Keys.homePortraitOnly))
        autoFormat = WallpaperFormat(rawValue: defaults.string(forKey: Keys.autoFormat) ?? "")
            ?? legacyFormat(Keys.randomPortraitOnly)
    }
}
