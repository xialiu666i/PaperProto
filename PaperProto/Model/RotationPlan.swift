import Foundation

struct RotationPlan: Codable {
    let sources: String
    let rotation: String
    let mode: Int
    let days: Int
    let favorites: Bool
    let keyword: String
    let color: String
    let edge: Int
    let hd: Bool
    let topic: String

    @MainActor init(settings:SettingsStore) {
        let filter=settings.gallery
        sources=Self.encode(filter.sources)
        rotation=settings.autoSources.map(Self.encode) ?? ""
        mode=UserDefaults.standard.integer(forKey:"rotation.mode")
        days=UserDefaults.standard.integer(forKey:"rotation.days")
        favorites=settings.randomSource == .favorites
        keyword=filter.keyword ?? ""
        color=filter.tint ?? ""
        edge=filter.minimum ?? 0
        hd=filter.highResolution
        topic=filter.topic == .anime ? "anime":filter.topic.keyword
    }

    private static func encode(_ sources:Set<GallerySource>)->String {
        sources.map { String(describing:$0) }.sorted().joined(separator:",")
    }
    private static func decode(_ value:String)->Set<GallerySource> {
        let names=value.components(separatedBy:",")
        return Set(GallerySource.allCases.filter { names.contains(String(describing:$0)) })
    }

    @MainActor func apply(_ settings:SettingsStore) throws {
        let feed=Self.decode(sources)
        guard !feed.isEmpty, (0...3).contains(mode), [0,7,30].contains(days), (0...99999).contains(edge) else {
            throw URLError(.cannotDecodeContentData)
        }
        // 只恢复可分享的选图条件，保留本机比例和定时触发方式。
        var filter=settings.gallery
        filter.sources=feed
        filter.topic=GalleryTopic.allCases.first { String(describing:$0)==topic } ?? .all
        filter.keyword=keyword
        filter.tint=color
        filter.minimum=edge
        filter.highResolution=hd
        let automatic=Self.decode(rotation)
        settings.gallery=filter
        settings.autoSources=automatic.isEmpty ? nil : automatic
        settings.randomSource=favorites ? .favorites:.online
        UserDefaults.standard.set(mode,forKey:"rotation.mode")
        UserDefaults.standard.set(days,forKey:"rotation.days")
    }
}
