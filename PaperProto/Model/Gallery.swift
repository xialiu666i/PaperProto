import Foundation

enum GallerySource: String, Codable, CaseIterable {
    case mixed = "综合"
    case photography = "摄影"
    case wallhaven = "Wallhaven"
}

enum GalleryTopic: String, Codable, CaseIterable {
    case all = "全部"
    case nature = "自然"
    case city = "城市"
    case ocean = "海洋"
    case space = "星空"
    case animals = "动物"
    case minimalism = "极简"
    case anime = "动漫"

    var keyword: String {
        switch self {
        case .all, .anime: return ""
        case .nature: return "nature"
        case .city: return "city"
        case .ocean: return "ocean"
        case .space: return "space"
        case .animals: return "animals"
        case .minimalism: return "minimalism"
        }
    }
}

enum WallpaperFormat: String, Codable, CaseIterable {
    case any = "全部方向"
    case portrait = "竖屏"
    case landscape = "横屏"
    case ultrawide = "超宽屏"
}

struct GalleryFilter: Codable, Equatable {
    var source: GallerySource = .mixed
    var topic: GalleryTopic = .all
    var format: WallpaperFormat = .portrait
    var highResolution = false
    var latest = false

    // 摄影图库未提供主题标签，选中具体主题后由 Wallhaven 搜索，来源菜单同步显示。
    mutating func select(topic: GalleryTopic) {
        self.topic = topic
        if topic != .all { source = .wallhaven }
    }

    mutating func select(source: GallerySource) {
        self.source = source
        if source != .wallhaven { topic = .all }
    }

    func matches(_ photo: PaperPhoto) -> Bool {
        if highResolution && photo.resolutionTier == nil { return false }
        switch format {
        case .any: return true
        case .portrait: return photo.isPortrait
        case .landscape: return photo.aspectRatio > 1
        case .ultrawide: return photo.aspectRatio >= 2.3
        }
    }
}

enum Gallery {
    static func page(_ filter: GalleryFilter, number: Int, random: Bool = false) async throws -> PhotoPage {
        switch filter.source {
        case .photography:
            return try await photography(filter, number: number, random: random)
        case .wallhaven:
            return try await wallhaven(filter, number: number, random: random)
        case .mixed:
            // 两个图库各自取同一页，交替排图。一条线路临时离线时仍可浏览另一个图库。
            async let first = available { try await photography(filter, number: number, random: random) }
            async let second = available { try await wallhaven(filter, number: number, random: random) }
            let (photos, walls) = await (first, second)
            try Task.checkCancellation()
            guard photos != nil || walls != nil else { throw PaperAPIError.server("暂时无法连接图库，请检查网络后重试") }
            let left = photos?.entries ?? []
            let right = walls?.entries ?? []
            var entries: [PaperPhoto] = []
            for i in 0..<max(left.count, right.count) {
                if i < left.count { entries.append(left[i]) }
                if i < right.count { entries.append(right[i]) }
            }
            let more = photos?.after != nil || walls?.after != nil
            return PhotoPage(entries: entries, after: more ? String(number + 1) : nil)
        }
    }

    private static func available(_ load: () async throws -> PhotoPage) async -> PhotoPage? {
        do { return try await load() }
        catch {
            if !Task.isCancelled { print("[岚屿] 综合图库单源请求失败 \(error)") }
            return nil
        }
    }

    private static func photography(_ filter: GalleryFilter, number: Int, random: Bool) async throws -> PhotoPage {
        let api = PaperAPI.shared
        let page: PhotoPage
        if random {
            let batch = try await api.randomPhotos(count: 24)
            page = PhotoPage(entries: batch, after: nil)
        } else {
            let name = filter.latest ? "Latest" : "Discover"
            let fallback = filter.latest ? PaperLists.latest : PaperLists.discover
            let id = await api.listID(named: name) ?? fallback
            try Task.checkCancellation()
            let params = filter.format == .portrait ? ["orien": "portrait"] : nil
            page = try await api.photos(listID: id, after: number > 1 ? String(number) : nil, filters: params)
        }
        let matches = page.entries.filter(filter.matches)
        print("[岚屿] 摄影 第 \(number) 页，匹配 \(matches.count)/\(page.entries.count)")
        let next = page.after.flatMap(Int.init).flatMap { $0 > number ? String($0) : nil }
        return PhotoPage(entries: matches, after: next)
    }

    private struct SearchResult: Decodable {
        struct Meta: Decodable { let lastPage: Int }
        struct Item: Decodable {
            struct Thumbs: Decodable {
                let original: String?
                let large: String?
            }
            let id: String
            let purity: String
            let dimensionX: Int
            let dimensionY: Int
            let path: String
            let url: String
            let colors: [String]?
            let thumbs: Thumbs

            var photo: PaperPhoto? {
                guard purity == "sfw", !id.isEmpty, !path.isEmpty, dimensionX > 0, dimensionY > 0 else { return nil }
                // 与 Windows 共用 ID 前缀，避免收藏冲突。original 保留全景及竖图的原始构图。
                let thumb = thumbs.original ?? thumbs.large
                return PaperPhoto(id: "wh-" + id, type: "wallhaven", color: colors?.first, blurHash: nil,
                                  creator: nil, urls: PhotoURLs(full: path, raw: nil, thumb: thumb, small: thumb, wp: nil),
                                  width: dimensionX, height: dimensionY, link: url, linkable: true, heading: "Wallhaven · \(id)")
            }
        }
        let data: [Item]
        let meta: Meta
    }

    private static func wallhaven(_ filter: GalleryFilter, number: Int, random: Bool) async throws -> PhotoPage {
        var components = URLComponents(string: "https://wallhaven.cc/api/v1/search")!
        let sort = random ? "random" : (filter.latest ? "date_added" : "favorites")
        var params = [URLQueryItem(name: "purity", value: "100"), URLQueryItem(name: "sorting", value: sort)]
        switch filter.format {
        case .any: break
        case .portrait: params.append(URLQueryItem(name: "ratios", value: "portrait"))
        case .landscape: params.append(URLQueryItem(name: "ratios", value: "landscape"))
        case .ultrawide: params.append(URLQueryItem(name: "ratios", value: "21x9,32x9"))
        }
        if filter.topic == .anime {
            params.append(URLQueryItem(name: "categories", value: "010"))
        } else if filter.topic != .all {
            params.append(URLQueryItem(name: "q", value: filter.topic.keyword))
        }
        params.append(URLQueryItem(name: "page", value: String(number)))
        components.queryItems = params
        guard let url = components.url else { throw PaperAPIError.invalidURL }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
        request.setValue("Lanyu-iOS/0.1", forHTTPHeaderField: "User-Agent")
        let (data, response) = try await URLSession.shared.data(for: request)
        if let http = response as? HTTPURLResponse, http.statusCode != 200 {
            throw PaperAPIError.http(http.statusCode)
        }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let result = try decoder.decode(SearchResult.self, from: data)
        let matches = result.data.compactMap(\.photo).filter(filter.matches)
        print("[岚屿] Wallhaven \(filter.topic.rawValue) 第 \(number) 页，匹配 \(matches.count)/\(result.data.count)")
        return PhotoPage(entries: matches, after: number < result.meta.lastPage ? String(number + 1) : nil)
    }
}
