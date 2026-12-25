import Foundation
import Combine

/// GitHub 正式版和随包发布的备用清单使用相同字段。只根据版本号构造本仓库的下载地址。
struct AppRelease: Decodable {
    struct Asset: Decodable {
        let name: String
        let size: Int
    }

    let tagName: String
    let assets: [Asset]
    let draft: Bool
    let prerelease: Bool

    func newerVersion(than current: String) throws -> String? {
        guard !draft, !prerelease, tagName.hasPrefix("v") else { throw URLError(.badServerResponse) }
        let version = String(tagName.dropFirst())
        let installed = try Self.components(current)
        let published = try Self.components(version)
        guard installed.lexicographicallyPrecedes(published) else { return nil }
        guard assets.contains(where: { $0.name == "Lanyu-iOS-\(version)-unsigned.ipa" && $0.size > 0 }) else {
            throw URLError(.fileDoesNotExist)
        }
        return version
    }

    // 按数字逐段比较，确保 0.10.0 晚于 0.9.0，且不把测试标签当成正式版。
    private static func components(_ version: String) throws -> [Int] {
        let parts = version.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3 else { throw URLError(.cannotParseResponse) }
        return try parts.map { part in
            guard let value = Int(part), value >= 0, String(value) == part else {
                throw URLError(.cannotParseResponse)
            }
            return value
        }
    }
}

@MainActor
final class AppUpdates: ObservableObject {
    static let releases = "https://github.com/xialiu666i/PaperProto/releases"
    static let current = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "—"

    @Published private(set) var available: String?
    @Published private(set) var checking = false
    @Published private(set) var message: String?
    private var nextCheck = Date.distantPast

    func check(manual: Bool = false) async {
        guard !checking, manual || Date() >= nextCheck else { return }
        checking = true
        defer { checking = false }
        let endpoints = [
            "https://api.github.com/repos/xialiu666i/PaperProto/releases/latest",
            "\(Self.releases)/latest/download/Lanyu-update.json"
        ]
        for endpoint in endpoints {
            do {
                var request = URLRequest(url: URL(string: endpoint)!, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 12)
                request.setValue("Lanyu-iOS/\(Self.current)", forHTTPHeaderField: "User-Agent")
                let (data, response) = try await URLSession.shared.data(for: request)
                guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
                    throw URLError(.badServerResponse)
                }
                let decoder = JSONDecoder()
                decoder.keyDecodingStrategy = .convertFromSnakeCase
                let release = try decoder.decode(AppRelease.self, from: data)
                available = try release.newerVersion(than: Self.current)
                nextCheck = Date().addingTimeInterval(24 * 60 * 60)
                message = available == nil ? "已是最新版本" : nil
                print("[岚屿] 检查更新 \(endpoint)，当前 \(Self.current)，发布 \(release.tagName)")
                return
            } catch {
                if Task.isCancelled { return }
                print("[岚屿] 更新检查失败 \(endpoint) \(error.localizedDescription)")
            }
        }
        // 网络异常时避免每次切回前台都重试，设置页仍可立即手动检查。
        nextCheck = Date().addingTimeInterval(15 * 60)
        available = nil
        message = "检查失败，请重试或查看发布页"
    }
}
