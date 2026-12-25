import SwiftUI

@main
struct PaperProtoApp: App {
    @StateObject private var library = LibraryStore.shared
    @StateObject private var settings = SettingsStore.shared

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(library)
                .environmentObject(settings)
                .preferredColorScheme(settings.appearance.scheme)
                .tint(Lanyu.accent)
        }
    }
}
