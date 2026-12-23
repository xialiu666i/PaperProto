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

    /// 自动换壁纸的可选间隔（小时）
    static let intervalOptions: [Int] = [1, 2, 3, 4, 6, 8, 12, 24]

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

    /// 自动换壁纸间隔（小时），用于生成快捷指令的触发时间表
    @Published var changeIntervalHours: Int {
        didSet { UserDefaults.standard.set(changeIntervalHours, forKey: Keys.changeIntervalHours) }
    }

    /// 按间隔生成的每天触发时间（从 08:00 开始，每 N 小时一次，共 24 / N 次）
    var triggerTimes: [String] {
        let interval = max(1, min(24, changeIntervalHours))
        let count = 24 / interval
        return (0..<count).map { index in
            let hour = (8 + index * interval) % 24
            return String(format: "%02d:00", hour)
        }
    }

    /// 例如 "08:00、14:00、20:00、02:00"
    var triggerTimesText: String {
        triggerTimes.joined(separator: "、")
    }

    private enum Keys {
        static let randomSource = "paper.settings.randomSource"
        static let randomPortraitOnly = "paper.settings.randomPortraitOnly"
        static let homePortraitOnly = "paper.settings.homePortraitOnly"
        static let changeIntervalHours = "paper.settings.changeIntervalHours"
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
        let savedInterval = defaults.integer(forKey: Keys.changeIntervalHours)
        changeIntervalHours = Self.intervalOptions.contains(savedInterval) ? savedInterval : 6
    }
}
