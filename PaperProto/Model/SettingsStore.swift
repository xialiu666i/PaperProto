import SwiftUI

/// App 设置（参考 macOS 版 pap.er 的「随机壁纸 / 壁纸库 / 关于」结构）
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

    /// 随机 / 自动换壁纸快捷指令是否只挑竖屏壁纸（默认开启）
    @Published var randomPortraitOnly: Bool {
        didSet { UserDefaults.standard.set(randomPortraitOnly, forKey: Keys.randomPortraitOnly) }
    }

    /// 壁纸页是否只显示竖屏壁纸（默认开启）
    @Published var homePortraitOnly: Bool {
        didSet { UserDefaults.standard.set(homePortraitOnly, forKey: Keys.homePortraitOnly) }
    }

    private enum Keys {
        static let randomSource = "paper.settings.randomSource"
        static let randomPortraitOnly = "paper.settings.randomPortraitOnly"
        static let homePortraitOnly = "paper.settings.homePortraitOnly"
    }

    private init() {
        let defaults = UserDefaults.standard
        let raw = defaults.string(forKey: Keys.randomSource) ?? RandomSource.online.rawValue
        randomSource = RandomSource(rawValue: raw) ?? .online
        if defaults.object(forKey: Keys.randomPortraitOnly) == nil {
            randomPortraitOnly = true
        } else {
            randomPortraitOnly = defaults.bool(forKey: Keys.randomPortraitOnly)
        }
        if defaults.object(forKey: Keys.homePortraitOnly) == nil {
            homePortraitOnly = true
        } else {
            homePortraitOnly = defaults.bool(forKey: Keys.homePortraitOnly)
        }
    }
}
