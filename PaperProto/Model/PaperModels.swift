import Foundation
import CoreGraphics

struct PhotoURLs: Codable, Hashable {
    let full: String?
    let raw: String?
    let thumb: String?
    let small: String?
    let wp: String?
}

struct PaperPhoto: Identifiable, Codable, Hashable {
    let id: String
    let type: String?
    let color: String?
    let blurHash: String?
    let creator: String?
    let urls: PhotoURLs
    let width: Int?
    let height: Int?
    let link: String?
    let linkable: Bool?
    let heading: String?

    /// 原图宽高比（宽 / 高）
    var aspectRatio: CGFloat {
        guard let width, let height, width > 0, height > 0 else { return 1 }
        return CGFloat(width) / CGFloat(height)
    }

    /// 网格里展示用的比例，避免极端长图把单列撑得过高
    var gridAspectRatio: CGFloat {
        min(max(aspectRatio, 0.62), 1.45)
    }

    /// 是否竖屏（高 > 宽）
    func retention(_ w:Int,_ h:Int)->CGFloat {
        let relative=aspectRatio*CGFloat(max(h,1))/CGFloat(max(w,1))
        return min(relative,1/relative)
    }
    var isPortrait: Bool {
        guard let width, let height, width > 0, height > 0 else { return false }
        return height > width
    }

    var resolutionText: String? {
        guard let width, let height, width > 0, height > 0 else { return nil }
        return "\(width) × \(height)"
    }

    /// 卡片和详情共用的分辨率分级
    enum ResolutionTier {
        case k4
        case k5

        var label: String {
            switch self {
            case .k4: return "4K"
            case .k5: return "5K"
            }
        }
    }

    /// 长边 ≥ 5120 记 5K，≥ 3840 记 4K，其余不显示角标
    var resolutionTier: ResolutionTier? {
        guard let width, let height, width > 0, height > 0 else { return nil }
        let longest = max(width, height)
        if longest >= 5120 { return .k5 }
        if longest >= 3840 { return .k4 }
        return nil
    }

    var source: GallerySource {
        if id.hasPrefix("wh-") { return .wallhaven }
        if id.hasPrefix("wiki-") { return .commons }
        if id.hasPrefix("nasa-") { return .nasa }
        if id.hasPrefix("met-") { return .met }
        if id.hasPrefix("eso-") { return .eso }
        return .photography
    }

    var galleryName: String { source.rawValue }

    var titleText: String {
        if let heading, !heading.isEmpty { return heading }
        if let creator, !creator.isEmpty { return creator }
        return "未命名壁纸"
    }

    var linkURL: URL? {
        guard let link, linkable != false else { return nil }
        return URL(string: link)
    }

    var thumbURL: URL? { makeURL(urls.thumb ?? urls.small ?? urls.full) }
    var previewURL: URL? { makeURL(urls.small ?? urls.thumb ?? urls.full) }
    var fullURL: URL? { makeURL(urls.full ?? urls.wp ?? urls.raw ?? urls.small ?? urls.thumb) }

    private func makeURL(_ string: String?) -> URL? {
        if id.range(of:"^local-[0-9a-f]{64}$", options:.regularExpression) != nil {
            return URL.applicationSupportDirectory.appending(path:"imports/\(id).jpg")
        }
        guard let string, let url = URL(string:string), ["http","https"].contains(url.scheme) else { return nil }
        return url
    }
}

struct PaperList: Identifiable, Codable, Hashable {
    let id: String
    let name: String
    let type: String?
    let link: String?
    let position: Int?
    let description: String?
}

struct PhotoPage {
    let entries: [PaperPhoto]
    let after: String?
}

/// 摄影图库的备用栏目 ID
enum PaperLists {
    static let discover = "37cbb42f-c0e0-4a62-8232-9c1bbdc757fe"
    static let latest = "f91f9660-4168-4ca0-91dd-690e170a8b49"
    static let portrait = "018a2304-9e21-444e-aeac-a28e590ad7c5"
}
