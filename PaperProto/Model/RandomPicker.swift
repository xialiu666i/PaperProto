import Foundation

/// 发现页和快捷指令共用候选规则。收藏没有完整的主题标签，只按原图比例和清晰度筛选。
enum RandomPicker {
    static func pick(filter: GalleryFilter, useFavorites: Bool) async throws -> PaperPhoto? {
        if !useFavorites {
            do {
                let page = try await Gallery.page(filter, number: 1, random: true)
                if let photo = page.entries.randomElement() { return photo }
                if filter.source == .photography {
                    let fallback = try await Gallery.page(filter, number: Int.random(in: 1...8))
                    return fallback.entries.randomElement()
                }
                return nil
            } catch {
                try Task.checkCancellation()
                // 主题搜索失败时不能用无标签的收藏冒充匹配结果。
                guard filter.topic == .all else { throw error }
                print("[岚屿] 在线随机失败，尝试匹配的收藏 \(error.localizedDescription)")
                let favorites = await MainActor.run { LibraryStore.shared.favorites }
                guard let photo = favorites.filter(filter.matches).randomElement() else { throw error }
                return photo
            }
        }
        let favorites = await MainActor.run { LibraryStore.shared.favorites }
        return favorites.filter(filter.matches).randomElement()
    }
}
