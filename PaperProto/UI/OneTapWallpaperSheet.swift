import SwiftUI

/// 详情页「一键设为壁纸」的首次引导：导入一次「岚屿 一键设壁纸」快捷指令，之后一点就换
struct OneTapWallpaperSheet: View {
    @Environment(\.wallpaperPalette) private var palette
    let onImport: () -> Void
    let onRun: () -> Void
    let onManualGuide: () -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    step(number: "1", title: "导入快捷指令", detail: "在分享面板选「快捷指令」并确认添加。也可以先存储到「文件」，再点开导入。")
                    step(number: "2", title: "指定要替换的墙纸", detail: "打开「岚屿 一键设壁纸」，在「设置壁纸（照片）」中选一张照片墙纸。可先到系统设置的「墙纸」中添加。")
                    step(number: "3", title: "返回岚屿", detail: "点「已导入，立即换这张」。以后在详情页点「设为壁纸」即可。")

                    Button(action: onImport) {
                        HStack(spacing: 6) {
                            Image(systemName: "square.and.arrow.down")
                            Text("导入「岚屿 一键设壁纸」")
                                .font(.system(size: 15, weight: .semibold))
                        }
                        .foregroundStyle(.black)
                        .frame(maxWidth: .infinity)
                        .frame(height: 46)
                        .background(palette.fill, in: Capsule())
                    }
                    .buttonStyle(.plain)

                    Button(action: onRun) {
                        Text("已导入，立即换这张")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.primary)
                            .frame(maxWidth: .infinity)
                            .frame(height: 42)
                            .background(.primary.opacity(0.09), in: Capsule())
                    }
                    .buttonStyle(.plain)

                    Button(action: onManualGuide) {
                        Text("查看手动设置步骤")
                            .font(.system(size: 13))
                            .foregroundStyle(Lanyu.muted)
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.plain)
                }
                .padding(20)
            }
            .background(Lanyu.canvas.ignoresSafeArea())
            .navigationTitle("一键设为壁纸")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("完成") { dismiss() }
                }
            }
        }
    }

    private func step(number: String, title: String, detail: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text(number)
                .font(.system(size: 13, weight: .bold, design: .rounded))
                .foregroundStyle(.black)
                .frame(width: 24, height: 24)
                .background(palette.fill, in: Circle())
            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.primary)
                Text(detail)
                    .font(.system(size: 12))
                    .foregroundStyle(Lanyu.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
