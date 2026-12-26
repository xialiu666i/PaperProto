import AppIntents
import UniformTypeIdentifiers
import Foundation

enum WallpaperIntentError: Error, CustomLocalizedStringResourceConvertible {
    case noWallpaper
    case emptyFavorites
    case lowPower

    var localizedStringResource: LocalizedStringResource {
        switch self {
        case .lowPower: return "低电量模式，已暂停自动取图"
        case .noWallpaper:
            return "没取到随机壁纸，请检查网络后重试"
        case .emptyFavorites:
            return "收藏中没有符合当前条件的壁纸"
        }
    }
}

/// 快捷指令动作：随机取一张壁纸，输出图片文件，交给系统「设置壁纸」动作使用。
/// 取图规则跟随 App 设置页：随机来源（在线随机 / 我的收藏）与轮换比例。
/// 不打开 App、无界面，可在「快捷指令」个人自动化里息屏/锁屏时后台执行。
struct RandomWallpaperIntent: AppIntent {
    static var title: LocalizedStringResource { "随机壁纸" }

    static var description: IntentDescription {
        IntentDescription("按岚屿选定的图库、主题、清晰度和轮换比例取一张壁纸，搭配系统的「设置壁纸」动作即可自动更换壁纸。")
    }

    static var openAppWhenRun: Bool { false }

    func perform() async throws -> some IntentResult & ReturnsValue<IntentFile> & ProvidesDialog {
        if UserDefaults.standard.bool(forKey:"rotation.battery") && ProcessInfo.processInfo.isLowPowerModeEnabled {
            throw WallpaperIntentError.lowPower
        }
        let options = await MainActor.run {
            (filter: SettingsStore.shared.rotationFilter,
             useFavorites: SettingsStore.shared.randomSource == .favorites)
        }

        if await CloudLibrary.shared.automatic { await CloudLibrary.shared.sync() }
        let queued = await MainActor.run {
            let library=LibraryStore.shared
            return library.rows("q:"+library.device+":").reversed().first { row in
                guard let p=row.value.photo else {return false}
                return library.available(p) && !library.blocked(p) && options.filter.matches(p)
            }
        }
        let photo:PaperPhoto?
        if let queued {photo=queued.value.photo}
        else {photo=try await RandomPicker.pick(filter:options.filter,useFavorites:options.useFavorites,rotation:true)}
        guard let photo, let url = photo.fullURL ?? photo.previewURL else {
            throw options.useFavorites ? WallpaperIntentError.emptyFavorites : WallpaperIntentError.noWallpaper
        }

        let data = try await ImageLoader.shared.downloadData(for: url)
        if let queued {await LibraryStore.shared.mark(queued.key,false,text:"done")}
        await LibraryStore.shared.remember(photo,output:true)
        let ext = url.pathExtension.isEmpty ? "jpg" : url.pathExtension
        let file = IntentFile(data: data, filename: "岚屿-\(photo.id).\(ext)", type: UTType(filenameExtension: ext) ?? .image)
        // 已导入的自动化在取图后交给系统执行，岚屿只能获知本次输出的图片。
        let color = WallpaperAccent.sample(data: data)
        try Task.checkCancellation()
        if let color {
            await SettingsStore.shared.recordWallpaperColor(color)
        } else {
            print("[岚屿] 自动轮换取色失败，保留原主题色")
        }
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

struct AlbumWallpaperIntent: AppIntent {
    static var title:LocalizedStringResource { "从收藏夹取壁纸" }
    static var openAppWhenRun:Bool {false}
    @Parameter(title:"收藏夹名称") var album:String
    func perform() async throws -> some IntentResult & ReturnsValue<IntentFile> {
        let photo=await MainActor.run {
            let library=LibraryStore.shared
            return library.members(album).filter { !library.blocked($0) && SettingsStore.shared.rotationFilter.matches($0) }.randomElement()
        }
        guard let photo,let url=photo.fullURL else {throw WallpaperIntentError.emptyFavorites}
        let data=try await ImageLoader.shared.downloadData(for:url)
        await LibraryStore.shared.remember(photo,output:true)
        return .result(value:IntentFile(data:data,filename:"岚屿.jpg",type:.image))
    }
}

struct ImportWallpaperIntent: AppIntent {
    static var title:LocalizedStringResource { "导入岚屿壁纸库" }
    static var openAppWhenRun:Bool {false}
    @Parameter(title:"图片",supportedContentTypes:[.image]) var file:IntentFile
    func perform() async throws -> some IntentResult {
        try await LibraryStore.shared.importPhoto(file.data)
        return .result()
    }
}
