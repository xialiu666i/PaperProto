import SwiftUI

/// 已缓存图片：列出本机已缓存原图的壁纸，可点开预览、收藏、一键设为壁纸
struct CachedImagesView: View {
    @StateObject private var cache = CacheLibraryStore.shared
    @EnvironmentObject private var library: LibraryStore

    var body: some View {
        ScrollView {
            if cache.photos.isEmpty {
                emptyState
            } else {
                let columns = Masonry.split(cache.photos)
                HStack(alignment: .top, spacing: 10) {
                    ForEach(0..<2, id: \.self) { index in
                        LazyVStack(spacing: 10) {
                            ForEach(columns[index]) { photo in
                                NavigationLink {
                                    WallpaperDetailView(photo: photo)
                                } label: {
                                    WallpaperCell(photo: photo)
                                }
                                .buttonStyle(.plain)
                                .contextMenu {
                                    Button {
                                        library.toggleFavorite(photo)
                                    } label: {
                                        Label(
                                            library.isFavorite(photo) ? "取消收藏" : "设为收藏",
                                            systemImage: library.isFavorite(photo) ? "heart.slash" : "heart"
                                        )
                                    }
                                }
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
        .navigationTitle("已缓存图片")
        .navigationBarTitleDisplayMode(.inline)
    }

    private var emptyState: some View {
        VStack(spacing: 14) {
            Image(systemName: "photo.stack")
                .font(.system(size: 40, weight: .medium))
                .foregroundStyle(.white.opacity(0.35))
            Text("还没有缓存的图片")
                .font(.headline)
                .foregroundStyle(.white.opacity(0.85))
            Text("打开壁纸详情页后，原图会缓存到本机并出现在这里；点开可预览，点右上角心形或长按可设为收藏")
                .font(.footnote)
                .foregroundStyle(.white.opacity(0.5))
                .multilineTextAlignment(.center)
                .padding(.horizontal, 40)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 150)
    }
}
