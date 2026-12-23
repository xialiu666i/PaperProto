import SwiftUI

struct FavoritesView: View {
    @EnvironmentObject private var library: LibraryStore

    var body: some View {
        NavigationStack {
            ScrollView {
                if library.favorites.isEmpty {
                    emptyState
                } else {
                    let columns = Masonry.split(library.favorites)
                    HStack(alignment: .top, spacing: 10) {
                        ForEach(0..<2, id: \.self) { index in
                            LazyVStack(spacing: 10) {
                                ForEach(columns[index]) { photo in
                                    NavigationLink(value: photo) {
                                        WallpaperCell(photo: photo)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.top, 4)
                    .padding(.bottom, 24)
                }
            }
            .background(Color.black.ignoresSafeArea())
            .navigationTitle("收藏")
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
                .foregroundStyle(.white.opacity(0.35))
            Text("还没有收藏的壁纸")
                .font(.headline)
                .foregroundStyle(.white.opacity(0.85))
            Text("在壁纸预览页点右上角的心形，就能把喜欢的壁纸收藏到这里")
                .font(.footnote)
                .foregroundStyle(.white.opacity(0.5))
                .multilineTextAlignment(.center)
                .padding(.horizontal, 40)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 150)
    }
}
