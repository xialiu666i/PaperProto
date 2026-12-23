import SwiftUI

/// 详情页「一键设为壁纸」的首次引导：导入一次「pap.er 一键设壁纸」快捷指令，之后一点就换
struct OneTapWallpaperSheet: View {
    let onImport: () -> Void
    let onRun: () -> Void
    let onManualGuide: () -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    intro
                    step(number: "1", title: "导入「pap.er 一键设壁纸」快捷指令", detail: "点下面的按钮，在弹出的分享面板里选「快捷指令」并确认添加（只需一次）。如果面板里没有「快捷指令」，选「存储到文件」，再到「文件」App 里点这个文件也能导入。")
                    step(number: "2", title: "在快捷指令里指定要改的墙纸", detail: "打开「pap.er 一键设壁纸」，把「设置壁纸（照片）」动作的「墙纸」槽位选成一张「照片」类型的墙纸（建议在 设置 → 墙纸 → 添加新壁纸 → 照片 专门建一张）。只需选一次，以后每次都会替换这张的图片。")
                    step(number: "3", title: "回来点「一键设为壁纸」", detail: "在任意壁纸详情页点「一键设为壁纸」，就会把当前这张图交给快捷指令，直接换成你的壁纸。")

                    Button(action: onImport) {
                        HStack(spacing: 6) {
                            Image(systemName: "square.and.arrow.down")
                            Text("导入「pap.er 一键设壁纸」快捷指令")
                                .font(.system(size: 15, weight: .semibold))
                        }
                        .foregroundStyle(.black)
                        .frame(maxWidth: .infinity)
                        .frame(height: 46)
                        .background(Color.white, in: Capsule())
                    }
                    .buttonStyle(.plain)

                    Button(action: onRun) {
                        Text("已导入，立即换这张")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.white)
                            .frame(maxWidth: .infinity)
                            .frame(height: 42)
                            .background(.white.opacity(0.14), in: Capsule())
                    }
                    .buttonStyle(.plain)

                    Button(action: onManualGuide) {
                        Text("不想用快捷指令？查看手动设置步骤")
                            .font(.system(size: 13))
                            .foregroundStyle(.white.opacity(0.55))
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.plain)
                }
                .padding(20)
            }
            .background(Color(red: 0.06, green: 0.06, blue: 0.07).ignoresSafeArea())
            .navigationTitle("一键设为壁纸")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("完成") { dismiss() }
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    private var intro: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("把当前这张壁纸交给「快捷指令」直接换成手机壁纸")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(.white.opacity(0.88))
            Text("iOS 不允许 App 自己改壁纸，所以由快捷指令完成最后一步；第一次配置好之后，在详情页点一下就会自动换好。")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.5))
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func step(number: String, title: String, detail: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text(number)
                .font(.system(size: 13, weight: .bold, design: .rounded))
                .foregroundStyle(.black)
                .frame(width: 24, height: 24)
                .background(Color.white, in: Circle())
            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.white)
                Text(detail)
                    .font(.system(size: 12))
                    .foregroundStyle(.white.opacity(0.55))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
