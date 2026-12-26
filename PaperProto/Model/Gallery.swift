import Foundation

enum GallerySource: String, Codable, CaseIterable {
    case photography = "摄影"
    case wallhaven = "Wallhaven"
    case commons = "维基精选"
    case nasa = "NASA"
    case eso = "ESO 星空"
    case met = "大都会艺术"

    var icon: String {
        switch self {
        case .photography: return "camera"
        case .wallhaven: return "photo.stack"
        case .commons: return "mountain.2"
        case .nasa: return "globe.americas"
        case .eso: return "sparkles"
        case .met: return "building.columns"
        }
    }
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
    var sources = Set(GallerySource.allCases)
    var topic: GalleryTopic = .all
    var format: WallpaperFormat = .portrait
    var highResolution = false
    var latest = false
    var keyword: String?
    var tint: String?
    var minimum: Int?
    var fit: Bool?
    var native: Bool?
    var screenWidth: Int?
    var screenHeight: Int?

    var activeSources: Set<GallerySource> { topic == .all && (keyword ?? "").isEmpty && (tint ?? "").isEmpty ? sources : [.wallhaven] }

    // 先迁移旧版单选项，再解码其余条件，避免升级后清掉用户的比例与清晰度。
    static func saved(_ data: Data) -> GalleryFilter? {
        guard var fields = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        if let old = fields["source"] as? String, fields["sources"] == nil {
            fields["sources"] = old == "综合" ? ["摄影", "Wallhaven"] : [old]
        }
        guard let migrated = try? JSONSerialization.data(withJSONObject: fields),
              let filter = try? JSONDecoder().decode(Self.self, from: migrated), !filter.sources.isEmpty else { return nil }
        return filter
    }

    func matches(_ photo: PaperPhoto) -> Bool {
        if let width=screenWidth, let height=screenHeight {
            if fit == true && photo.retention(width,height)<0.9 { return false }
            if native == true && ((photo.width ?? 0)<width || (photo.height ?? 0)<height) {return false}
        }
        if max(photo.width ?? 0,photo.height ?? 0) < (minimum ?? 0) {return false}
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
        let selected = GallerySource.allCases.filter(filter.activeSources.contains)
        // 按选中顺序轮流取一张，网络返回顺序不影响排列。随机时每个有结果的源仅投一张候选。
        let pages = await withTaskGroup(of: (GallerySource, PhotoPage?).self) { group in
            for source in selected {
                group.addTask {
                    do {
                        if await GalleryHealth.shared.recent(source) == false { return (source, nil) }
                        return (source, try await load(source, filter: filter, number: number, random: random))
                    } catch {
                        if !Task.isCancelled { print("[岚屿] \(source.rawValue) 请求失败 \(error.localizedDescription)") }
                        return (source, nil)
                    }
                }
            }
            var loaded: [GallerySource: PhotoPage] = [:]
            for await (source, page) in group { loaded[source] = page }
            return selected.compactMap { loaded[$0] }
        }
        try Task.checkCancellation()
        guard !pages.isEmpty else { throw PaperAPIError.server("所选图库暂时无法访问，请重新检测或更换图库") }
        if random {
            return PhotoPage(entries: pages.compactMap { $0.entries.randomElement() }, after: nil)
        }
        var entries: [PaperPhoto] = []
        for i in 0..<(pages.map { $0.entries.count }.max() ?? 0) {
            for page in pages where i < page.entries.count { entries.append(page.entries[i]) }
        }
        var seen=Set<URL>()
        entries=entries.filter { photo in photo.fullURL.map { seen.insert($0).inserted } ?? true }
        return PhotoPage(entries: entries, after: pages.contains { $0.after != nil } ? String(number + 1) : nil)
    }

    static func load(_ source: GallerySource, filter: GalleryFilter, number: Int, random: Bool) async throws -> PhotoPage {
        switch source {
        case .photography:
            let result = try await photography(filter, number: number, random: random)
            if random && result.entries.isEmpty {
                return try await photography(filter, number: Int.random(in: 1...8), random: false)
            }
            return result
        case .wallhaven:
            return try await wallhaven(filter, number: number, random: random)
        case .commons, .nasa, .eso, .met:
            return try await collections(source, filter: filter, number: number, random: random)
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
        if let color=filter.tint,!color.isEmpty { params.append(URLQueryItem(name:"colors",value:color)) }
        if let query=filter.keyword,!query.isEmpty {
            params.append(URLQueryItem(name:"q",value:query))
        } else if filter.topic == .anime {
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
