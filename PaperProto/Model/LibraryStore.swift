import SwiftUI

/// 本地收藏库（UserDefaults 持久化）
@MainActor
final class LibraryStore: ObservableObject {
    static let shared = LibraryStore()

    @Published private(set) var favorites: [PaperPhoto] = []

    private let storageKey = "paper.favorites.v1"

    private init() {
        load()
    }

    func isFavorite(_ photo: PaperPhoto) -> Bool {
        favorites.contains { $0.id == photo.id }
    }

    func toggleFavorite(_ photo: PaperPhoto) {
        if let index = favorites.firstIndex(where: { $0.id == photo.id }) {
            favorites.remove(at: index)
            Haptics.tap()
        } else {
            favorites.insert(photo, at: 0)
            Haptics.success()
        }
        save()
    }

    /// 清空收藏（已保存到相册的图片不受影响）
    func clearAll() {
        favorites.removeAll()
        save()
        Haptics.success()
    }

    private func load() {
        guard let data = UserDefaults.standard.data(forKey: storageKey),
              let items = try? JSONDecoder().decode([PaperPhoto].self, from: data) else { return }
        favorites = items
    }

    private func save() {
        if let data = try? JSONEncoder().encode(favorites) {
            UserDefaults.standard.set(data, forKey: storageKey)
        }
    }
}
