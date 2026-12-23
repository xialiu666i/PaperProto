import SwiftUI

/// 已缓存图片记录：原图成功加载（写入本地缓存）后记下对应的壁纸信息，
/// 供「设置 → 壁纸库 → 已缓存图片」列表展示、收藏与一键设壁纸。
@MainActor
final class CacheLibraryStore: ObservableObject {
    static let shared = CacheLibraryStore()

    @Published private(set) var photos: [PaperPhoto] = []

    private let storageKey = "paper.cached.photos.v1"
    private let limit = 300

    private init() {
        load()
    }

    /// 记录一张已缓存原图的壁纸（最近的在最前）
    func record(_ photo: PaperPhoto) {
        if let index = photos.firstIndex(where: { $0.id == photo.id }) {
            guard index != 0 else { return }
            photos.remove(at: index)
        }
        photos.insert(photo, at: 0)
        if photos.count > limit {
            photos = Array(photos.prefix(limit))
        }
        save()
    }

    /// 清空图片缓存时一并清掉记录
    func clear() {
        photos.removeAll()
        save()
    }

    private func load() {
        guard let data = UserDefaults.standard.data(forKey: storageKey),
              let items = try? JSONDecoder().decode([PaperPhoto].self, from: data) else { return }
        photos = items
    }

    private func save() {
        if let data = try? JSONEncoder().encode(photos) {
            UserDefaults.standard.set(data, forKey: storageKey)
        }
    }
}
