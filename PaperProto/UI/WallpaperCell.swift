import SwiftUI

struct WallpaperCell: View {
    let photo: PaperPhoto
    var panoramic = false
    @EnvironmentObject private var library: LibraryStore

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        (Color(hex: photo.color) ?? Lanyu.surface)
            .aspectRatio(panoramic ? min(photo.aspectRatio, 3.6) : photo.gridAspectRatio, contentMode: .fit)
            .overlay {
                RemoteImage(url: photo.thumbURL, contentMode: .fill) {
                    Color.clear
                }
            }
            .overlay {
                LinearGradient(colors: [.clear, .black.opacity(0.7)],
                               startPoint: UnitPoint(x: 0.5, y: 0.62), endPoint: .bottom)
            }
            .overlay(alignment: .bottomLeading) {
                Text(photo.creator.flatMap { $0.isEmpty ? nil : $0 } ?? photo.resolutionText ?? photo.titleText)
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .padding(12)
            }
            .overlay(alignment: .topLeading) {
                if let tier = photo.resolutionTier {
                    ResolutionBadge(tier: tier).padding(10)
                }
            }
            .clipShape(shape)
            .overlay(shape.strokeBorder(.white.opacity(0.1)))
            .contentShape(shape)
            .overlay(alignment: .topTrailing) {
                favoriteButton
            }
    }

    private var favoriteButton: some View {
        let favorite = library.isFavorite(photo)
        return Button {
            library.toggleFavorite(photo)
        } label: {
            Image(systemName: favorite ? "heart.fill" : "heart")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(favorite ? Lanyu.coral : Color.white)
                .frame(width: 30, height: 30)
                .background(.black.opacity(0.55), in: Circle())
                .frame(width: 46, height: 46)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(favorite ? "取消收藏" : "收藏")
    }
}
