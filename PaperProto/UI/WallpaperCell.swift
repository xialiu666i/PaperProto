import SwiftUI

struct WallpaperCell: View {
    let photo: PaperPhoto
    @EnvironmentObject private var library: LibraryStore

    var body: some View {
        ZStack(alignment: .topTrailing) {
            (Color(hex: photo.color) ?? Color(white: 0.14))
                .overlay {
                    RemoteImage(url: photo.thumbURL, contentMode: .fill) {
                        Color.clear
                    }
                }
                .clipped()

            LinearGradient(
                colors: [.clear, .black.opacity(0.55)],
                startPoint: .center,
                endPoint: .bottom
            )
            .allowsHitTesting(false)

            HStack {
                Spacer()
                favoriteButton
            }
            .padding(8)

            VStack {
                Spacer()
                HStack {
                    Text(photo.creator ?? photo.titleText)
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(.white.opacity(0.9))
                        .lineLimit(1)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(.black.opacity(0.28), in: Capsule())
                    Spacer(minLength: 0)
                }
            }
            .padding(8)
            .allowsHitTesting(false)
        }
        .aspectRatio(photo.gridAspectRatio, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay(alignment: .topLeading) {
            if let tier = photo.resolutionTier {
                ResolutionBadge(tier: tier)
                    .padding(8)
            }
        }
        .overlay {
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .strokeBorder(.white.opacity(0.06), lineWidth: 1)
        }
        .contentShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
    }

    private var favoriteButton: some View {
        Button {
            library.toggleFavorite(photo)
        } label: {
            Image(systemName: library.isFavorite(photo) ? "heart.fill" : "heart")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(library.isFavorite(photo) ? Color.red : Color.white)
                .frame(width: 30, height: 30)
                .background(.ultraThinMaterial, in: Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(library.isFavorite(photo) ? "取消收藏" : "收藏")
    }
}
