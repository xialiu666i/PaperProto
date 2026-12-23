import SwiftUI

enum Masonry {
    /// 按累计高度把图片分进两列（瀑布流），让两列高度尽量接近，避免网格同行被撑高留黑块
    static func split(_ photos: [PaperPhoto]) -> [[PaperPhoto]] {
        var columns: [[PaperPhoto]] = [[], []]
        var heights: [CGFloat] = [0, 0]
        for photo in photos {
            let target = heights[0] <= heights[1] ? 0 : 1
            columns[target].append(photo)
            heights[target] += 1 / max(photo.gridAspectRatio, 0.1)
        }
        return columns
    }
}
