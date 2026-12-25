import Foundation
import CoreGraphics
import ImageIO

/// 和 Windows 一样按色相分成 12 组，降低黑边、灰色背景和小面积高光的权重。
enum WallpaperAccent {
    static func sample(data: Data) -> Int? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 96
        ]
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
        return sample(image: image)
    }

    static func sample(image: CGImage) -> Int? {
        let side = 64
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8,
                                      bytesPerRow: side * 4, space: space,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue),
              let data = context.data else { return nil }
        context.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
        defer { withExtendedLifetime(context) {} }
        let pixels = data.assumingMemoryBound(to: UInt8.self)
        var weights = [Double](repeating: 0, count: 12)
        var sums = [SIMD3<Double>](repeating: .zero, count: 12)
        var brightness = 0.0
        var count = 0
        for i in stride(from: 0, to: side * side * 4, by: 4) where pixels[i + 3] >= 128 {
            let rgb = SIMD3(Double(pixels[i]), Double(pixels[i + 1]), Double(pixels[i + 2])) / Double(pixels[i + 3])
            let high = rgb.max()
            let low = rgb.min()
            brightness += (high + low) * 0.5
            count += 1
            let delta = high - low
            guard high >= 0.12, delta / high >= 0.12 else { continue }
            let sector: Double
            if high == rgb.x {
                sector = (rgb.y - rgb.z) / delta
            } else if high == rgb.y {
                sector = (rgb.z - rgb.x) / delta + 2
            } else {
                sector = (rgb.x - rgb.y) / delta + 4
            }
            let bucket = Int((sector + 6) * 2) % 12
            let weight = delta * (0.35 + 0.65 * delta / high)
            weights[bucket] += weight
            sums[bucket] += rgb * weight
        }
        guard count > 0, let best = weights.indices.max(by: { weights[$0] < weights[$1] }) else { return nil }
        if weights.reduce(0, +) / Double(count) < 0.008 {
            let gray = min(0.68, max(0.42, brightness / Double(count)))
            return pack(SIMD3(repeating: gray))
        }
        return pack(sums[best] / weights[best])
    }

    // 主按钮上使用黑字，浅色背景上的文字则需要较深的同色系。与安卓使用同一组亮度边界。
    static func readable(_ rgb: Int, lightSurface: Bool) -> Int {
        var color = SIMD3(Double(rgb >> 16 & 255), Double(rgb >> 8 & 255), Double(rgb & 255)) / 255
        // 先等比提亮暗部，保留主色饱和度。浅色壁纸还需限制亮度，避免按钮融入白底。
        if !lightSurface && (0.1...0.75).contains(color.max()) {
            color *= 0.75 / color.max()
        }
        func linear(_ value: Double) -> Double {
            value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        func luminance() -> Double {
            linear(color.x) * 0.2126 + linear(color.y) * 0.7152 + linear(color.z) * 0.0722
        }
        while luminance() > (lightSurface ? 0.15 : 0.57) { color *= 0.92 }
        if !lightSurface {
            while luminance() < 0.30 { color = color * 0.92 + SIMD3(repeating: 0.08) }
        }
        return pack(color)
    }

    private static func pack(_ color: SIMD3<Double>) -> Int {
        let bytes = color * 255.0
        return Int(bytes.x.rounded()) << 16 | Int(bytes.y.rounded()) << 8 | Int(bytes.z.rounded())
    }
}
