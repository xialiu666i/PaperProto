import SwiftUI

@MainActor
final class FeedViewModel: ObservableObject {
    @Published private(set) var photos: [PaperPhoto] = []
    @Published private(set) var columns: [[PaperPhoto]] = [[], []]
    @Published private(set) var isLoading = false
    @Published private(set) var isLoadingMore = false
    @Published private(set) var errorMessage: String?

    private var filter: GalleryFilter?
    private var nextPage: Int?
    private var generation = 0
    private var moreTask: Task<Void, Never>?
    private let startCursorKey = "paper.home.startCursor"

    func load(_ selection: GalleryFilter) async {
        if filter == selection, !photos.isEmpty { return }
        filter = selection
        photos = []
        columns = [[], []]
        nextPage = nil
        let saved = UserDefaults.standard.string(forKey: startCursorKey)
        await fetch(page: max(Int(saved ?? "") ?? 1, 1))
    }

    func refresh() async {
        await fetch(page: Int.random(in: 1...24))
    }

    private func fetch(page: Int) async {
        guard let filter else { return }
        moreTask?.cancel()
        generation += 1
        let request = generation
        isLoading = true
        isLoadingMore = false
        errorMessage = nil
        defer { if request == generation { isLoading = false } }
        do {
            var start = page
            var result = try await read(filter, page: start)
            if result.entries.isEmpty && start > 1 {
                start = 1
                result = try await read(filter, page: start)
            }
            guard request == generation else { return }
            photos = []
            append(result)
            if photos.isEmpty { errorMessage = "没有符合条件的壁纸，试试调整筛选" }
            UserDefaults.standard.set(String(start), forKey: startCursorKey)
        } catch {
            guard request == generation, !Task.isCancelled else { return }
            print("[岚屿] 图库加载失败 \(error.localizedDescription)")
            errorMessage = error.localizedDescription
        }
    }

    /// 比例和清晰度在本地复核。连续空页限制请求次数，避免稀有组合无限翻页。
    private func read(_ filter: GalleryFilter, page: Int) async throws -> PhotoPage {
        var cursor = page
        for attempt in 1...3 {
            try Task.checkCancellation()
            let result = try await Gallery.page(filter, number: cursor)
            try Task.checkCancellation()
            guard result.entries.isEmpty, attempt < 3, let next = result.after.flatMap(Int.init), next > cursor else {
                return result
            }
            cursor = next
        }
        return PhotoPage(entries: [], after: nil)
    }

    private func append(_ page: PhotoPage) {
        var seen = Set(photos.map(\.id))
        let fresh = page.entries.filter { !LibraryStore.shared.blocked($0) && seen.insert($0.id).inserted }
        photos.append(contentsOf: fresh)
        columns = Masonry.split(photos)
        nextPage = fresh.isEmpty ? nil : page.after.flatMap(Int.init)
    }

    func loadMoreIfNeeded(current photo: PaperPhoto) {
        guard photo.id == photos.last?.id, !isLoading, !isLoadingMore, let nextPage, let filter else { return }
        isLoadingMore = true
        let request = generation
        moreTask = Task {
            defer { if request == generation { isLoadingMore = false } }
            do {
                let result = try await read(filter, page: nextPage)
                guard request == generation else { return }
                append(result)
            } catch {
                if !Task.isCancelled { print("[岚屿] 翻页失败 \(error.localizedDescription)") }
            }
        }
    }
}
