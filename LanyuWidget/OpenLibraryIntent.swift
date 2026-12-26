import AppIntents
import Foundation

struct OpenLibraryIntent: AppIntent {
    static let title: LocalizedStringResource = "打开岚屿壁纸库"
    static let openAppWhenRun = true
    @MainActor func perform() async throws -> some IntentResult {
        UserDefaults.standard.set(true,forKey:"lanyu.openLibrary")
        NotificationCenter.default.post(name:.init("lanyu.openLibrary"),object:nil)
        return .result()
    }
}
