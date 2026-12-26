import SwiftUI

struct FavoritesView: View {
    @EnvironmentObject private var library: LibraryStore

    @State private var shelf = "全部"
    @State private var query = ""
    private var shown: [PaperPhoto] {
        let items: [PaperPhoto]
        switch shelf {
        case "历史": items=library.photos("h:")
        case "最近删除": items=library.photos("f:",on:false)
        case "屏蔽": items=library.photos("b:")
        case "本地": items=library.favorites.filter { $0.id.hasPrefix("local-") }
        case "全部": items=library.favorites
        default: items=library.members(String(shelf.dropFirst(4)))
        }
        guard !query.isEmpty else { return items }
        return items.filter { [$0.titleText,$0.creator ?? "",$0.resolutionText ?? "",$0.galleryName,$0.id].joined(separator:" ").localizedCaseInsensitiveContains(query) }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                ShelfHeader(shelf:$shelf)
                if shown.isEmpty {
                    emptyState
                } else {
                    let columns = Masonry.split(shown)
                    HStack(alignment: .top, spacing: 10) {
                        ForEach(0..<2, id: \.self) { index in
                            LazyVStack(spacing: 10) {
                                ForEach(columns[index]) { photo in
                                    NavigationLink(value: photo) {
                                        WallpaperCell(photo: photo)
                                    }
                                    .buttonStyle(.plain)
                                    .contextMenu { LibraryOptions(photo:photo) }
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 4)
                    .padding(.bottom, 24)
                }
            }
            .background(Lanyu.canvas.ignoresSafeArea())
            .navigationTitle("壁纸库")
            .searchable(text:$query,prompt:"标题、作者、分辨率")
            .navigationBarTitleDisplayMode(.large)
            .navigationDestination(for: PaperPhoto.self) { photo in
                WallpaperDetailView(photo: photo)
            }
        }
    }

    private var emptyState: some View {
        VStack(spacing: 14) {
            Image(systemName: "heart")
                .font(.system(size: 40, weight: .medium))
                .foregroundStyle(.tint)
            Text("暂无匹配的壁纸")
                .font(.headline)
                .foregroundStyle(Lanyu.muted)
            Text("轻点壁纸右上角的心形，把喜欢的照片留在这里。")
                .font(.footnote)
                .foregroundStyle(Lanyu.muted)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 40)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 150)
    }
}
