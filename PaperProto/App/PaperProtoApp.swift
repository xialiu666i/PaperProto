import SwiftUI

@main
struct PaperProtoApp: App {
    @StateObject private var library = LibraryStore.shared
    @StateObject private var settings = SettingsStore.shared

    var body: some Scene {
        WindowGroup {
            let palette = Lanyu.Palette(rgb: settings.followWallpaper ? settings.wallpaperRGB : nil)
            RootView()
                .environment(\.wallpaperPalette, palette)
                .environmentObject(library)
                .environmentObject(settings)
                .preferredColorScheme(settings.appearance.scheme)
                .tint(palette.tint)
        }
    }
}
