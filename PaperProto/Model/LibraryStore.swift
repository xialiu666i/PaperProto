import SwiftUI
import CryptoKit
import ImageIO
import UniformTypeIdentifiers

struct LibraryRecord: Codable {
    let at: Int64
    let by: String
    let on: Bool
    let photo: PaperPhoto?
    let text: String
}

struct LibraryDocument: Codable {
    var version = 1
    var records: [String: LibraryRecord] = [:]

    mutating func merge(_ other: Self) throws {
        let limit = Int64(Date().timeIntervalSince1970 * 1000) + 86_400_000
        guard other.version == 1, other.records.values.allSatisfy({ $0.at >= 0 && $0.at <= limit }) else {
            throw URLError(.cannotDecodeContentData)
        }
        // 离线设备的旧收藏不能覆盖更新的删除记录。同一毫秒用设备 ID 打破平局。
        for (key, incoming) in other.records {
            if let old = records[key], (old.at, old.by) >= (incoming.at, incoming.by) { continue }
            records[key] = incoming
        }
        compact()
    }

    mutating func compact() {
        let history = records.filter { $0.key.hasPrefix("h:") }.sorted { $0.value.at > $1.value.at }
        for (key, _) in history.dropFirst(300) { records.removeValue(forKey: key) }
    }
}

@MainActor
final class LibraryStore: ObservableObject {
    static let shared = LibraryStore()
    @Published private(set) var document = LibraryDocument()
    @Published private(set) var favorites: [PaperPhoto] = []
    let device: String
    private var clock: Int64 = 0
    private let file = URL.applicationSupportDirectory.appending(path: "library-v1.json")
    @Published var failure: String?

    private init() {
        let prefs = UserDefaults.standard
        device = prefs.string(forKey: "lanyu.device") ?? UUID().uuidString.lowercased()
        prefs.set(device, forKey: "lanyu.device")
        do {
            if FileManager.default.fileExists(atPath: file.path) {
                document = try JSONDecoder().decode(LibraryDocument.self, from: Data(contentsOf: file))
            } else if let data = prefs.data(forKey: "paper.favorites.v1") {
                let old = try JSONDecoder().decode([PaperPhoto].self, from: data)
                for (i, photo) in old.reversed().enumerated() {
                    document.records["f:"+photo.id] = LibraryRecord(at: Int64(i+1), by: device, on: true, photo: photo, text: "")
                }
                persist(sync: false)
            }
            refresh()
        } catch {
            failure = "读取壁纸库失败"
            print("[岚屿] 壁纸库读取失败 \(error.localizedDescription)")
        }
    }

    func rows(_ prefix: String, on: Bool = true) -> [(key: String, value: LibraryRecord)] {
        document.records.filter { $0.key.hasPrefix(prefix) && $0.value.on == on }
            .sorted { $0.value.at > $1.value.at }
    }
    // 同步文档保留完整记录；只有原图在本机可用时才显示卡片或消费队列。
    func available(_ photo: PaperPhoto) -> Bool {
        guard photo.id.hasPrefix("local-") else { return true }
        guard let url = photo.fullURL, url.isFileURL else { return false }
        return FileManager.default.fileExists(atPath: url.path)
    }

    func photos(_ prefix: String, on: Bool = true) -> [PaperPhoto] {
        var seen = Set<String>()
        return rows(prefix, on: on).compactMap(\.value.photo).filter { seen.insert($0.id).inserted && available($0) }
    }
    var groups: [String] { rows("g:").map { String($0.key.dropFirst(2)) } }
    func active(_ key: String) -> Bool { document.records[key]?.on == true }
    func isFavorite(_ photo: PaperPhoto) -> Bool { active("f:"+photo.id) }
    func blocked(_ photo: PaperPhoto) -> Bool { active("b:"+photo.id) }
    func members(_ name: String) -> [PaperPhoto] {
        var list=photos("m:\(name):").filter(isFavorite)
        if let id=document.records["cover:"+name]?.text,let i=list.firstIndex(where:{$0.id==id}) {
            let cover=list.remove(at:i)
            list.insert(cover,at:0)
        }
        return list
    }
    func rename(_ old:String,to name:String?) {
        if let name {
            mark("g:"+name,true,save:false)
            mark("r:"+name,active("r:"+old),save:false)
            mark("cover:"+name,true,text:document.records["cover:"+old]?.text ?? "",save:false)
        }
        for p in rows("m:\(old):").compactMap(\.value.photo) {
            if let name {mark("m:\(name):"+p.id,true,p,save:false)}
            mark("m:\(old):"+p.id,false,p,save:false)
        }
        mark("cover:"+old,false,save:false)
        mark("r:"+old,false,save:false)
        mark("g:"+old,false)
    }
    func usage(_ photo: PaperPhoto) -> String? {
        var next: [String: Int64] = [:]
        var duration: Int64 = 0
        var applied = 0
        var outputs = 0
        var latest: Date?
        for (_, row) in rows("h:") {
            // 每条屏幕时间线单独计算。快捷指令取图只能证明已输出，不能把它当作设置成功。
            let screen = row.text == "Lock" ? "lock" : "home"
            let key = row.by + ":" + screen
            let end = next[key]
            next[key] = row.text == "output" ? nil : row.at
            guard row.photo?.id == photo.id else { continue }
            if latest == nil { latest = Date(timeIntervalSince1970: Double(row.at) / 1000) }
            if row.text == "output" { outputs += 1; continue }
            applied += 1
            if let end { duration += end - row.at }
        }
        guard let latest else { return nil }
        var text = "\(latest.formatted(date: .abbreviated, time: .shortened)) · 设置 \(applied) 次"
        if outputs > 0 { text += " · 取图 \(outputs) 次" }
        if duration >= 60_000 { text += " · 约 \(duration / 60_000) 分钟" }
        return text
    }

    var daily: [PaperPhoto] {
        let day=Calendar.current.startOfDay(for:.now).timeIntervalSince1970
        let filter=SettingsStore.shared.gallery
        var ids=Set<String>()
        let all = favorites + CacheLibraryStore.shared.photos
        var ranked = [(String,PaperPhoto)]()
        for photo in all where ids.insert(photo.id).inserted && !blocked(photo) && filter.matches(photo) {
            let input=Data("\(day):\(photo.id)".utf8)
            let rank=SHA256.hash(data:input).map { String(format:"%02x",$0) }.joined()
            ranked.append((rank,photo))
        }
        ranked.sort { first,second in first.0 < second.0 }
        return ranked.prefix(12).map { $0.1 }
    }
    var rotationPool: [PaperPhoto] {
        let groups = groups.filter { active("r:"+$0) }
        return favorites.filter { photo in
            !blocked(photo) && (groups.isEmpty || groups.contains { active("m:\($0):"+photo.id) })
        }
    }

    func toggleFavorite(_ photo: PaperPhoto) {
        mark("f:"+photo.id, !isFavorite(photo), photo)
        Haptics.tap()
    }

    func assign(_ photo: PaperPhoto, group: String) {
        let key = "m:\(group):"+photo.id
        let selected = isFavorite(photo) && active(key)
        if !isFavorite(photo) { mark("f:"+photo.id, true, photo, save: false) }
        mark(key, !selected, photo)
    }
    func remember(_ photo: PaperPhoto, output: Bool = false) {
        mark("h:\(device):\(UUID().uuidString)", true, photo, text: output ? "output" : "applied")
    }
    func mark(_ key: String, _ on: Bool, _ photo: PaperPhoto? = nil, text: String = "", save: Bool = true) {
        clock = max(clock+1, Int64(Date().timeIntervalSince1970 * 1000))
        document.records[key] = LibraryRecord(at: clock, by: device, on: on, photo: photo, text: text)
        if save { persist() }
    }

    func clearAll() {
        for photo in favorites { mark("f:"+photo.id, false, photo, save: false) }
        persist()
        Haptics.success()
    }

    func merge(_ other: LibraryDocument) throws {
        try document.merge(other)
        persist(sync: false)
        if failure != nil { throw CocoaError(.fileWriteUnknown) }
    }
    func refresh() {
        clock = max(clock, document.records.values.map(\.at).max() ?? 0)
        favorites = photos("f:")
    }
    func persist(sync: Bool = true) {
        document.compact()
        refresh()
        do {
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try JSONEncoder().encode(document).write(to: file, options: .atomic)
            failure = nil
            if sync { CloudLibrary.shared.schedule() }
        } catch {
            failure = "保存壁纸库失败"
            print("[岚屿] 壁纸库写入失败 \(error.localizedDescription)")
        }
    }

    func importPhoto(_ data: Data) async throws {
        let photo = try await Task.detached(priority: .userInitiated) {
            try Self.storeImport(data)
        }.value
        mark("f:" + photo.id, true, photo)
    }

    nonisolated private static func storeImport(_ source: Data) throws -> PaperPhoto {
        guard source.count <= 64 << 20, let input = CGImageSourceCreateWithData(source as CFData, nil),
              let info = CGImageSourceCopyPropertiesAtIndex(input, 0, nil) as? [CFString: Any],
              let type = CGImageSourceGetType(input) as String?,
              var width = info[kCGImagePropertyPixelWidth] as? Int,
              var height = info[kCGImagePropertyPixelHeight] as? Int, width > 0, height > 0 else {
            throw URLError(.cannotDecodeContentData)
        }
        var data = source
        // 相机原片可能依赖 HEIC 或 EXIF 方向。先按方向导出兼容版本，再计算三端共用的内容 ID。
        let orientation = info[kCGImagePropertyOrientation] as? Int ?? 1
        if ![UTType.jpeg, .png, .webP].contains(where: { $0.identifier == type }) || orientation != 1 {
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: 6144
            ]
            guard let image = CGImageSourceCreateThumbnailAtIndex(input, 0, options as CFDictionary),
                  let jpeg = UIImage(cgImage: image).jpegData(compressionQuality: 0.96) else {
                throw URLError(.cannotDecodeContentData)
            }
            data = jpeg
            width = image.width
            height = image.height
            print("[岚屿] 已按拍摄方向转换导入图片 \(width)×\(height)")
        }
        guard data.count <= 64 << 20, width <= 100_000_000 / height else {
            throw URLError(.dataLengthExceedsMaximum)
        }
        let id = "local-" + SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        let url = URL.applicationSupportDirectory.appending(path: "imports/\(id).jpg")
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
        let location = "https://local.lanyu.invalid/" + id
        return PaperPhoto(id: id, type: "local", color: nil, blurHash: nil, creator: nil,
            urls: PhotoURLs(full: location, raw: nil, thumb: location, small: nil, wp: nil),
            width: width, height: height, link: nil, linkable: false, heading: "本地图片")
    }
}
