import Foundation

/// 随机挑一张壁纸（App 内骰子按钮与快捷指令动作共用）
enum RandomPicker {
    /// - Parameters:
    ///   - portraitOnly: 是否只挑竖屏壁纸
    ///   - useFavorites: true 从「我的收藏」里挑，false 从在线栏目随机
    static func pick(portraitOnly: Bool, useFavorites: Bool) async throws -> PaperPhoto? {
        if useFavorites {
            let favorites = await MainActor.run { LibraryStore.shared.favorites }
            guard !favorites.isEmpty else { return nil }
            let portrait = favorites.filter(\.isPortrait)
            let pool = (portraitOnly && !portrait.isEmpty) ? portrait : favorites
            return pool.randomElement()
        }

        if portraitOnly {
            // 在线随机接口不支持按方向筛选：多取一批再挑竖屏的
            let batch = try await PaperAPI.shared.randomPhotos(count: 12)
            if let portrait = batch.first(where: \.isPortrait) {
                return portrait
            }
            // 一批里没有竖屏的，退回「竖屏」栏目随机取一张
            let page = try await PaperAPI.shared.photos(listID: PaperLists.portrait, filters: ["orien": "portrait"])
            return page.entries.randomElement()
        }

        let batch = try await PaperAPI.shared.randomPhotos(count: 1)
        return batch.first
    }
}
