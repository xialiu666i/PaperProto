import Foundation

/// 发现页和快捷指令共用候选规则。收藏没有完整的主题标签，只按原图比例和清晰度筛选。
enum RandomPicker {
    static func pick(filter: GalleryFilter, useFavorites: Bool, rotation:Bool=false) async throws -> PaperPhoto? {
        let recent = await MainActor.run { LibraryStore.shared.rows("h:").map(\.value) }
        let days=rotation ? UserDefaults.standard.integer(forKey:"rotation.days") : 0
        let cutoff=Int64(Date().timeIntervalSince1970*1000)-Int64(days)*86_400_000
        let skipped=Set(recent.filter{$0.at>cutoff}.compactMap{$0.photo?.id})
        let previous=Set(recent.prefix(50).compactMap{$0.photo?.id})
        let personalize = rotation && !useFavorites && UserDefaults.standard.integer(forKey: "rotation.mode") == 4
        let weights: [GallerySource: Int] = await MainActor.run {
            guard personalize else { return [:] }
            let library = LibraryStore.shared
            return library.favorites.reduce(into: [:]) { totals, photo in
                guard !photo.id.hasPrefix("local-"), !library.blocked(photo) else { return }
                totals[photo.source] = min(5, totals[photo.source, default: 1] + 1)
            }
        }
        func choose(_ list:[PaperPhoto])->PaperPhoto? {
            let eligible=list.filter{!skipped.contains($0.id)}
            let fresh = eligible.filter { !previous.contains($0.id) }
            let pool = fresh.isEmpty ? eligible : fresh
            guard personalize else { return pool.randomElement() }
            // 仅给可用候选加权，单个图库最多占五份，已勾选的新图库也始终有机会。
            return pool.flatMap { Array(repeating: $0, count: weights[$0.source, default: 1]) }.randomElement()
        }
        if !useFavorites {
            do {
                let page = try await Gallery.page(filter, number: 1, random: true)
                let options = await MainActor.run { page.entries.filter { !LibraryStore.shared.blocked($0) } }
                if let photo = choose(options) { return photo }
                return nil
            } catch {
                try Task.checkCancellation()
                // 主题搜索失败时不能用无标签的收藏冒充匹配结果。
                guard filter.topic == .all && (filter.keyword ?? "").isEmpty else { throw error }
                if UserDefaults.standard.bool(forKey:"rotation.offline") {
                    let cache = await MainActor.run { CacheLibraryStore.shared.photos.filter { !LibraryStore.shared.blocked($0) && filter.matches($0) && filter.activeSources.contains($0.source) } }
                    if let photo=choose(cache) {return photo}
                }
                print("[岚屿] 在线随机失败，尝试匹配的收藏 \(error.localizedDescription)")
                let favorites = await MainActor.run { LibraryStore.shared.rotationPool }
                guard let photo = choose(favorites.filter({ filter.activeSources.contains($0.source) && filter.matches($0) })) else { throw error }
                return photo
            }
        }
        let favorites = await MainActor.run { LibraryStore.shared.rotationPool }
        return choose(favorites.filter(filter.matches))
    }
}
