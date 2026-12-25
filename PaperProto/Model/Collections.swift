import Foundation

// 选择器和实际取图共享短期结果，过期后自动重试。失败状态只在内存中保存。
actor GalleryHealth {
    static let shared = GalleryHealth()
    private var checks: [GallerySource: (time: Date, works: Bool)] = [:]

    func recent(_ source: GallerySource) -> Bool? {
        guard let check = checks[source], Date().timeIntervalSince(check.time) < 600 else { return nil }
        return check.works
    }

    func record(_ source: GallerySource, works: Bool) {
        checks[source] = (Date(), works)
    }
}

extension Gallery {
    // 两个精选集仅内置官方链接、实测像素和署名，不把图片打进安装包。
    private static let curated: [String: [PaperPhoto]] = {
        guard let url = Bundle.main.url(forResource: "gallery", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let rows = try? JSONDecoder().decode([String: [PaperPhoto]].self, from: data) else {
            print("[岚屿] 精选图录加载失败")
            return [:]
        }
        return rows
    }()

    static func collections(_ source: GallerySource, filter: GalleryFilter, number: Int, random: Bool) async throws -> PhotoPage {
        let page = random ? Int.random(in: 1...4) : number
        let items: [PaperPhoto]
        let more: Bool
        switch source {
        case .met, .eso:
            let pool = (curated[source == .met ? "met" : "eso"] ?? []).filter(filter.matches)
            let offset = (number - 1) * 16
            items = random ? pool : Array(pool.dropFirst(offset).prefix(16))
            more = offset + 16 < pool.count
        case .commons:
            let offset = (page - 1) * 40
            let sort = filter.latest ? "&gsrsort=create_timestamp_desc" : ""
            let query = "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=filetype%3Abitmap%20incategory%3A%22Featured_pictures_of_landscapes%22&gsrnamespace=6&gsrlimit=40&gsroffset=\(offset)&prop=imageinfo&iiprop=size%7Curl%7Cextmetadata%7Cmime&iiurlwidth=500&iiextmetadatafilter=Artist%7CLicenseShortName&format=json&formatversion=2\(sort)"
            let result: Commons = try await fetch(query)
            items = (result.query?.pages ?? []).compactMap(\.photo).filter(filter.matches)
            more = result.continuation != nil
        case .nasa:
            let query = "https://images-api.nasa.gov/search?q=nebula&media_type=image&page=\(page)&page_size=80"
            let result: NASA = try await fetch(query)
            items = result.collection.items.compactMap(\.photo).filter(filter.matches)
            more = page * 80 < result.collection.metadata.total_hits
        default:
            return PhotoPage(entries: [], after: nil)
        }
        print("[岚屿] \(source.rawValue) 第 \(page) 页，匹配 \(items.count)")
        return PhotoPage(entries: items, after: more ? String(page + 1) : nil)
    }

    private static func fetch<T: Decodable>(_ address: String) async throws -> T {
        guard let url = URL(string: address) else { throw PaperAPIError.invalidURL }
        var request = URLRequest(url: url, timeoutInterval: 14)
        request.setValue("Lanyu/0.1 (+https://github.com/xialiu666i/PaperProto)", forHTTPHeaderField: "User-Agent")
        let (data, response) = try await URLSession.shared.data(for: request)
        if let http = response as? HTTPURLResponse, http.statusCode != 200 { throw PaperAPIError.http(http.statusCode) }
        return try JSONDecoder().decode(T.self, from: data)
    }

    // 列表可用不等于图片可用。只读文件头验证缩略图及大图，避开 200 的 HTML 验证页。
    static func canReach(_ source: GallerySource) async -> Bool {
        do {
            let page = try await load(source, filter: GalleryFilter(format: .any), number: 1, random: false)
            for photo in page.entries.prefix(2) {
                guard let thumb = photo.thumbURL, let full = photo.fullURL else { continue }
                async let preview = isImage(thumb)
                async let original = isImage(full)
                let valid = await (preview, original)
                if valid == (true, true) {
                    if !Task.isCancelled { await GalleryHealth.shared.record(source, works: true) }
                    return true
                }
            }
        } catch {
            print("[岚屿] \(source.rawValue) 图库检测失败 \(error.localizedDescription)")
        }
        if !Task.isCancelled { await GalleryHealth.shared.record(source, works: false) }
        return false
    }

    private static func isImage(_ url: URL) async -> Bool {
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 8)
        request.setValue("bytes=0-511", forHTTPHeaderField: "Range")
        do {
            let (stream, response) = try await URLSession.shared.bytes(for: request)
            defer { stream.task.cancel() }
            guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else { return false }
            var bytes: [UInt8] = []
            for try await byte in stream.prefix(12) { bytes.append(byte) }
            return bytes.starts(with: [255, 216, 255]) || bytes.starts(with: [137, 80, 78, 71])
                || (bytes.starts(with: "RIFF".utf8) && bytes.suffix(4).elementsEqual("WEBP".utf8))
        } catch { return false }
    }
}

private struct Commons: Decodable {
    enum CodingKeys: String, CodingKey { case query, continuation = "continue" }
    struct Continuation: Decodable { let gsroffset: Int }
    struct Results: Decodable { let pages: [Page] }
    struct Field: Decodable { let value: String }
    struct Image: Decodable {
        let width, height, size: Int
        let mime, url, descriptionurl: String
        let thumburl: String?
        let extmetadata: [String: Field]?
    }
    struct Page: Decodable {
        let pageid: Int
        let title: String
        let imageinfo: [Image]?

        var photo: PaperPhoto? {
            guard let image = imageinfo?.first, let thumb = image.thumburl,
                  ["image/jpeg", "image/png"].contains(image.mime),
                  image.size <= 32_000_000, image.width * image.height <= 60_000_000,
                  let license = image.extmetadata?["LicenseShortName"]?.value else { return nil }
            let artist = image.extmetadata?["Artist"]?.value
                .replacingOccurrences(of: "<[^>]+>", with: "", options: .regularExpression)
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? "Wikimedia Commons"
            return PaperPhoto(id: "wiki-\(pageid)", type: "commons", color: nil, blurHash: nil,
                              creator: "\(artist) · \(license)", urls: PhotoURLs(full: image.url, raw: nil, thumb: thumb, small: thumb, wp: nil),
                              width: image.width, height: image.height, link: image.descriptionurl, linkable: true,
                              heading: String(title.dropFirst(5)))
        }
    }
    let query: Results?
    let continuation: Continuation?
}

private struct NASA: Decodable {
    struct Collection: Decodable {
        struct Metadata: Decodable { let total_hits: Int }
        let metadata: Metadata
        let items: [Item]
    }
    struct Metadata: Decodable {
        let nasa_id, title: String
        let secondary_creator, center: String?
    }
    struct Asset: Decodable {
        let href: String
        let width, height, size: Int?
    }
    struct Item: Decodable {
        let data: [Metadata]
        let links: [Asset]?

        var photo: PaperPhoto? {
            // 同一条目可能同时含 TIFF、缩略图与 JPEG，使用可解码版本自身的尺寸。
            let images = (links ?? []).filter { asset in
                guard let w = asset.width, let h = asset.height, w > 0, h > 0,
                      w * h <= 42_000_000, (asset.size ?? 0) <= 30_000_000 else { return false }
                return asset.href.hasPrefix("https://") && [".jpg", ".jpeg", ".png"].contains(where: asset.href.lowercased().hasSuffix)
            }
            guard let info = data.first, let full = images.max(by: { ($0.width ?? 0) < ($1.width ?? 0) }),
                  max(full.width ?? 0, full.height ?? 0) >= 1500 else { return nil }
            let thumb = images.first(where: { $0.href.contains("~small.") }) ?? images[0]
            let credit = info.secondary_creator ?? "NASA / \(info.center ?? "JPL")"
            return PaperPhoto(id: "nasa-" + info.nasa_id, type: "nasa", color: nil, blurHash: nil, creator: credit,
                              urls: PhotoURLs(full: full.href, raw: nil, thumb: thumb.href, small: thumb.href, wp: nil),
                              width: full.width, height: full.height, link: "https://images.nasa.gov/details/\(info.nasa_id)",
                              linkable: true, heading: info.title)
        }
    }
    let collection: Collection
}
