import SwiftUI
import CryptoKit
import ImageIO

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
    func photos(_ prefix: String, on: Bool = true) -> [PaperPhoto] {
        var seen = Set<String>()
        return rows(prefix, on: on).compactMap(\.value.photo).filter { seen.insert($0.id).inserted }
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
        for p in photos("m:\(old):") {
            if let name {mark("m:\(name):"+p.id,true,p,save:false)}
            mark("m:\(old):"+p.id,false,p,save:false)
        }
        mark("cover:"+old,false,save:false)
        mark("r:"+old,false,save:false)
        mark("g:"+old,false)
    }
    func uses(_ photo:PaperPhoto) -> Int {
        rows("h:").filter { $0.value.photo?.id == photo.id }.count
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
    private func refresh() {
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

    func importPhoto(_ data: Data) throws {
        guard data.count <= 64<<20, let image = CGImageSourceCreateWithData(data as CFData, nil),
              let info = CGImageSourceCopyPropertiesAtIndex(image, 0, nil) as? [CFString:Any],
              let w = info[kCGImagePropertyPixelWidth] as? Int, let h = info[kCGImagePropertyPixelHeight] as? Int else {
            throw URLError(.cannotDecodeContentData)
        }
        let id = "local-" + SHA256.hash(data: data).map { String(format:"%02x",$0) }.joined()
        let url = URL.applicationSupportDirectory.appending(path:"imports/\(id).jpg")
        try FileManager.default.createDirectory(at:url.deletingLastPathComponent(), withIntermediateDirectories:true)
        try data.write(to:url, options:.atomic)
        let location = "https://local.lanyu.invalid/"+id
        let photo = PaperPhoto(id:id,type:"local",color:nil,blurHash:nil,creator:nil,
            urls:PhotoURLs(full:location,raw:nil,thumb:location,small:nil,wp:nil),
            width:w,height:h,link:nil,linkable:false,heading:"本地图片")
        mark("f:"+id,true,photo)
    }
}
