import AppIntents
import UniformTypeIdentifiers
import Foundation

enum WallpaperIntentError: Error, CustomLocalizedStringResourceConvertible {
    case noWallpaper
    case emptyFavorites

    var localizedStringResource: LocalizedStringResource {
        switch self {
        case .noWallpaper:
            return "没取到随机壁纸，请检查网络后重试"
        case .emptyFavorites:
            return "还没有收藏的壁纸，先在 pap.er 里收藏几张吧"
        }
    }
}

/// 快捷指令动作：随机取一张壁纸，输出图片文件，交给系统「设置壁纸」动作使用。
/// 取图规则跟随 App 设置页：随机来源（在线随机 / 我的收藏）与「仅竖屏」开关。
/// 不打开 App、无界面，可在「快捷指令」个人自动化里息屏/锁屏时后台执行。
struct RandomWallpaperIntent: AppIntent {
    static var title: LocalizedStringResource { "随机壁纸" }

    static var description: IntentDescription {
        IntentDescription("按 pap.er 设置页的「随机来源」和「仅竖屏」随机取一张壁纸，搭配系统的「设置壁纸」动作即可自动更换壁纸。")
    }

    static var openAppWhenRun: Bool { false }

    func perform() async throws -> some IntentResult & ReturnsValue<IntentFile> & ProvidesDialog {
        let options = await MainActor.run {
            (portraitOnly: SettingsStore.shared.randomPortraitOnly,
             useFavorites: SettingsStore.shared.randomSource == .favorites)
        }

        var photo: PaperPhoto?
        if options.useFavorites {
            photo = try? await RandomPicker.pick(portraitOnly: options.portraitOnly, useFavorites: true)
            if photo == nil {
                // 收藏为空时退回在线随机
                photo = try? await RandomPicker.pick(portraitOnly: options.portraitOnly, useFavorites: false)
            }
        } else {
            photo = try? await RandomPicker.pick(portraitOnly: options.portraitOnly, useFavorites: false)
            if photo == nil {
                // 在线取图失败（没网/接口异常）时，退回收藏里随机一张
                photo = try? await RandomPicker.pick(portraitOnly: options.portraitOnly, useFavorites: true)
            }
        }

        guard let photo, let url = photo.fullURL ?? photo.previewURL else {
            throw options.useFavorites ? WallpaperIntentError.emptyFavorites : WallpaperIntentError.noWallpaper
        }

        let data = try await ImageLoader.shared.downloadData(for: url)
        let ext = url.pathExtension.isEmpty ? "jpg" : url.pathExtension
        let file = IntentFile(data: data, filename: "pap.er-\(photo.id).\(ext)", type: .jpeg)
        return .result(value: file, dialog: "已取到随机壁纸")
    }
}

struct PaperShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: RandomWallpaperIntent(),
            phrases: [
                "用 \(.applicationName) 随机换壁纸"
            ],
            shortTitle: "随机壁纸",
            systemImageName: "photo.on.rectangle.angled"
        )
    }
}
