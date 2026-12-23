import SwiftUI

@MainActor
final class FeedViewModel: ObservableObject {
    let listName: String
    let fallbackListID: String
    /// 是否只展示竖屏壁纸（壁纸页的「仅竖屏」开关控制）
    var portraitOnly: Bool

    @Published private(set) var photos: [PaperPhoto] = []
    @Published private(set) var columns: [[PaperPhoto]] = [[], []]
    @Published private(set) var isLoading = false
    @Published private(set) var isLoadingMore = false
    @Published private(set) var errorMessage: String?

    private var listID: String
    private var after: String?
    private var didLoad = false
    private var isFetchingMore = false
    private var refreshGeneration = 0
    /// 记住上一次刷新到的那一页，退出 App 再打开时接着显示那一批（而不是回到第一页）
    private let startCursorKey = "paper.home.startCursor"

    private var filters: [String: String]? {
        portraitOnly ? ["orien": "portrait"] : nil
    }

    init(listName: String, fallbackListID: String, portraitOnly: Bool = true) {
        self.listName = listName
        self.fallbackListID = fallbackListID
        self.portraitOnly = portraitOnly
        self.listID = fallbackListID
    }

    func loadIfNeeded() async {
        guard !didLoad else { return }
        didLoad = true
        let saved = UserDefaults.standard.string(forKey: startCursorKey)
        await fetch(cursor: (saved?.isEmpty ?? true) ? nil : saved)
    }

    /// 切换「仅竖屏」后重新拉取当前栏目（筛选变了，页码重新从第一页开始）
    func setPortraitOnly(_ value: Bool) async {
        guard portraitOnly != value else { return }
        portraitOnly = value
        didLoad = true
        UserDefaults.standard.removeObject(forKey: startCursorKey)
        await fetch(cursor: nil)
    }

    /// 下拉刷新：随机挑一页，换一批壁纸（接口游标就是页码：after = "2" 表示第 2 页）
    func refresh() async {
        didLoad = true
        let page = Int.random(in: 1...24)
        print("[PaperProto] refresh() triggered -> page \(page)")
        await fetch(cursor: page <= 1 ? nil : String(page))
    }

    private func fetch(cursor: String?) async {
        refreshGeneration += 1
        let generation = refreshGeneration
        isLoading = true
        errorMessage = nil
        print("[PaperProto] fetch start cursor=\(cursor ?? "nil") cancelled=\(Task.isCancelled)")
        do {
            if let resolved = await PaperAPI.shared.listID(named: listName) {
                listID = resolved
            }
            let page = try await PaperAPI.shared.photos(listID: listID, after: cursor, filters: filters)
            print("[PaperProto] fetch cursor=\(cursor ?? "nil") entries=\(page.entries.count) first=\(String(page.entries.first?.id.prefix(8) ?? "-"))")
            guard generation == refreshGeneration else { return }
            if page.entries.isEmpty, cursor != nil {
                // 随机页超出范围：退回第一页
                let first = try await PaperAPI.shared.photos(listID: listID, after: nil, filters: filters)
                guard generation == refreshGeneration else { return }
                photos = first.entries
                columns = Masonry.split(photos)
                after = first.after
                UserDefaults.standard.removeObject(forKey: startCursorKey)
            } else {
                photos = page.entries
                columns = Masonry.split(photos)
                after = page.after
                // 记住这一批是从哪一页拉到的，下次打开 App 直接回到同一批
                if let cursor, !cursor.isEmpty {
                    UserDefaults.standard.set(cursor, forKey: startCursorKey)
                } else {
                    UserDefaults.standard.removeObject(forKey: startCursorKey)
                }
            }
        } catch {
            print("[PaperProto] fetch error: \(error) cancelled=\(Task.isCancelled)")
            guard generation == refreshGeneration else { return }
            errorMessage = error.localizedDescription
            didLoad = false
        }
        if generation == refreshGeneration {
            isLoading = false
        }
    }

    func loadMoreIfNeeded(current photo: PaperPhoto) {
        guard photo.id == photos.last?.id else { return }
        guard !isFetchingMore, !isLoading, let cursor = after, !cursor.isEmpty else { return }
        isFetchingMore = true
        isLoadingMore = true
        let generation = refreshGeneration
        let currentFilters = filters
        Task {
            defer {
                isFetchingMore = false
                isLoadingMore = false
            }
            do {
                let page = try await PaperAPI.shared.photos(listID: listID, after: cursor, filters: currentFilters)
                guard generation == refreshGeneration else { return }
                let existing = Set(photos.map(\.id))
                let fresh = page.entries.filter { !existing.contains($0.id) }
                photos.append(contentsOf: fresh)
                columns = Masonry.split(photos)
                // 没有新内容或游标没前进时停止翻页，避免反复请求
                if fresh.isEmpty || page.after == cursor {
                    after = nil
                } else {
                    after = page.after
                }
            } catch {
                // 加载更多失败不打断浏览，下次滚动到底部会再试
            }
        }
    }
}
