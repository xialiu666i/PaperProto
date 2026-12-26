import UIKit
import CryptoKit
import ImageIO

/// 轻量图片加载器：内存 NSCache + 磁盘缓存（Caches/paper-images）+ URLCache
final class ImageLoader {
    static let shared = ImageLoader()

    private let memory = NSCache<NSURL, UIImage>()
    private let session: URLSession
    private let diskDirectory: URL
    private let ioQueue = DispatchQueue(label: "paper.imageloader.io", qos: .utility)

    /// 预览解码的最大边长：5K/8K 原图按此尺寸降采样，避免解码后占满内存
    private let maxPixelSize: CGFloat = 4096

    private init() {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = 30
        config.timeoutIntervalForResource = 120
        config.requestCachePolicy = .returnCacheDataElseLoad
        config.urlCache = URLCache(memoryCapacity: 64 * 1024 * 1024, diskCapacity: 512 * 1024 * 1024)
        session = URLSession(configuration: config)

        memory.totalCostLimit = 160 * 1024 * 1024

        let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
        diskDirectory = caches.appendingPathComponent("paper-images", isDirectory: true)
        try? FileManager.default.createDirectory(at: diskDirectory, withIntermediateDirectories: true)
    }

    func memoryImage(for url: URL) -> UIImage? {
        memory.object(forKey: url as NSURL)
    }

    func image(for url: URL) async throws -> UIImage {
        if let cached = memoryImage(for: url) {
            return cached
        }

        let fileURL = diskURL(for: url)
        if let data = await readDisk(fileURL), let image = decode(data) {
            memory.setObject(image, forKey: url as NSURL, cost: image.cacheCost)
            return image
        }

        let data = try await downloadData(for: url)
        guard let image = decode(data) else {
            throw URLError(.cannotDecodeContentData)
        }
        memory.setObject(image, forKey: url as NSURL, cost: image.cacheCost)
        await writeDisk(data, to: fileURL)
        return image
    }

    /// 下载原始文件数据（不降采样），保存到相册时直接把原始文件交给系统
    func downloadData(for url: URL) async throws -> Data {
        if url.isFileURL {
            return try await Task.detached(priority:.utility) { try Data(contentsOf:url) }.value
        }
        if let cached = await readDisk(diskURL(for:url)) {return cached}
        let (data, response) = try await session.data(from: url)
        if let http = response as? HTTPURLResponse, !(200..<300).contains(http.statusCode) {
            throw URLError(.badServerResponse)
        }
        return data
    }

    /// 优先使用已加载的预览图。若系统在跳转期间回收了应用，再从磁盘或原图恢复。
    func wallpaperAccent(for url: URL) async -> Int? {
        if let image = memoryImage(for: url)?.cgImage {
            return WallpaperAccent.sample(image: image)
        }
        if let data = await readDisk(diskURL(for: url)), let rgb = WallpaperAccent.sample(data: data) {
            return rgb
        }
        do {
            print("[岚屿] 壁纸取色缓存未命中，重新读取原图")
            let data = try await downloadData(for: url)
            return WallpaperAccent.sample(data: data)
        } catch {
            print("[岚屿] 壁纸取色读取失败 \(error.localizedDescription)")
            return nil
        }
    }

    // MARK: - 缓存管理

    /// 磁盘图片缓存占用的字节数
    func diskCacheSize() -> Int64 {
        let keys: Set<URLResourceKey> = [.fileSizeKey, .isRegularFileKey]
        guard let enumerator = FileManager.default.enumerator(at: diskDirectory, includingPropertiesForKeys: Array(keys)) else {
            return 0
        }
        var total: Int64 = 0
        for case let url as URL in enumerator {
            let values = try? url.resourceValues(forKeys: keys)
            if values?.isRegularFile == true, let size = values?.fileSize {
                total += Int64(size)
            }
        }
        return total
    }

    /// 清空内存与磁盘图片缓存（不影响收藏与相册）
    func clearCaches() {
        memory.removeAllObjects()
        session.configuration.urlCache?.removeAllCachedResponses()
        try? FileManager.default.removeItem(at: diskDirectory)
        try? FileManager.default.createDirectory(at: diskDirectory, withIntermediateDirectories: true)
    }

    // MARK: - 解码

    private func decode(_ data: Data) -> UIImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else {
            return UIImage(data: data)
        }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixelSize,
            kCGImageSourceShouldCacheImmediately: true
        ]
        if let cgImage = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) {
            return UIImage(cgImage: cgImage)
        }
        return UIImage(data: data)
    }

    // 只用已落盘的收藏和缩略图。比较 9×8 采样的相邻明暗与平均颜色，供用户手动复核。
    func similar(_ photos: [PaperPhoto]) async -> Set<String> {
        var seen = [(id: String, edges: UInt64, color: [Int])]()
        var matches = Set<String>()
        for photo in photos {
            if Task.isCancelled { return [] }
            let files = [photo.fullURL, photo.thumbURL, photo.previewURL].compactMap { url in
                url.map { $0.isFileURL ? $0 : diskURL(for: $0) }
            }
            guard let path = files.first(where: { FileManager.default.fileExists(atPath: $0.path) }),
                  let sample = autoreleasepool(invoking: { signature(path) }) else { continue }
            for old in seen where (old.edges ^ sample.edges).nonzeroBitCount <= 5 {
                guard old.color.indices.allSatisfy({ abs(old.color[$0] - sample.color[$0]) <= 72 * 24 }) else { continue }
                matches.insert(old.id)
                matches.insert(photo.id)
            }
            seen.append((photo.id, sample.edges, sample.color))
        }
        print("[岚屿] 检查本机收藏 \(seen.count) 张，疑似相似 \(matches.count) 张")
        return matches
    }

    private func signature(_ url: URL) -> (edges: UInt64, color: [Int])? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 128
        ]
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
              let canvas = CGContext(data: nil, width: 9, height: 8, bitsPerComponent: 8, bytesPerRow: 36,
                                     space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
              let pixels = canvas.data?.assumingMemoryBound(to: UInt8.self) else { return nil }
        canvas.interpolationQuality = .high
        canvas.draw(image, in: CGRect(x: 0, y: 0, width: 9, height: 8))
        return withExtendedLifetime(canvas) {
            var edges: UInt64 = 0
            var color = [0, 0, 0]
            var previous = 0
            for i in 0..<72 {
                let rgb = (0..<3).map { Int(pixels[i * 4 + $0]) }
                for c in 0..<3 { color[c] += rgb[c] }
                let light = 3 * rgb[0] + 6 * rgb[1] + rgb[2]
                if i % 9 > 0 { edges = (edges << 1) | (light > previous ? 1 : 0) }
                previous = light
            }
            return (edges, color)
        }
    }

    // MARK: - 磁盘缓存

    private func diskURL(for url: URL) -> URL {
        let digest = SHA256.hash(data: Data(url.absoluteString.utf8))
        let name = digest.map { String(format: "%02x", $0) }.joined()
        return diskDirectory.appendingPathComponent(name)
    }

    private func readDisk(_ url: URL) async -> Data? {
        await withCheckedContinuation { continuation in
            ioQueue.async {
                continuation.resume(returning: try? Data(contentsOf: url))
            }
        }
    }

    private func writeDisk(_ data: Data, to url: URL) async {
        await withCheckedContinuation { continuation in
            ioQueue.async {
                try? data.write(to: url, options: .atomic)
                continuation.resume()
            }
        }
    }
}

private extension UIImage {
    /// 解码后的位图大约占多少字节，用于 NSCache 的 cost
    var cacheCost: Int {
        Int(size.width * size.height * scale * scale * 4)
    }
}
