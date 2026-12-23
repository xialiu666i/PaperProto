import SwiftUI
import UIKit

/// iOS 不允许第三方 App 直接设置壁纸，这里把「存相册 → 系统墙纸设置 → 快捷指令自动换壁纸」讲清楚
struct SetWallpaperGuide: View {
    let saveState: WallpaperSaveState
    let onSave: () -> Void
    /// false 时只展示「自动换壁纸」部分（从设置页进入）
    var showsManualSteps: Bool = true

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if showsManualSteps {
                        intro
                        stepOne
                        step(number: "2", title: "到系统墙纸里选它", detail: "打开「设置 → 墙纸 → 添加新墙纸 → 照片」，选择刚保存的那张图，按需设为锁屏、桌面或两者。")
                    }
                    autoSection
                    footnote
                }
                .padding(20)
            }
            .background(Color(red: 0.06, green: 0.06, blue: 0.07).ignoresSafeArea())
            .navigationTitle("设为壁纸")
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
        VStack(alignment: .leading, spacing: 8) {
            Text("iOS 没有向第三方 App 开放直接设置壁纸的接口，所以 macOS 版「一键设为桌面」没法照搬。")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(.white.opacity(0.85))
            Text("手动换按下面两步；想让手机自动换（息屏时也能换），看最下面的快捷指令方案。")
                .font(.system(size: 13))
                .foregroundStyle(.white.opacity(0.55))
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
    }

    private var stepOne: some View {
        HStack(alignment: .top, spacing: 14) {
            badge("1")
            VStack(alignment: .leading, spacing: 10) {
                Text("保存壁纸到相册")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.white)
                Text("先把这张壁纸存进「照片」，后面两步才能选到它。")
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(0.6))
                    .fixedSize(horizontal: false, vertical: true)

                Button(action: onSave) {
                    HStack(spacing: 6) {
                        if saveState == .saving {
                            ProgressView().controlSize(.small).tint(.black)
                        } else {
                            Image(systemName: saveState == .saved ? "checkmark" : "arrow.down.to.line")
                        }
                        Text(saveButtonTitle)
                            .font(.system(size: 14, weight: .semibold))
                    }
                    .foregroundStyle(.black)
                    .padding(.horizontal, 16)
                    .frame(height: 40)
                    .background(Color.white, in: Capsule())
                }
                .buttonStyle(.plain)
                .disabled(saveState == .saving || saveState == .saved)
                .opacity(saveState == .saved ? 0.7 : 1)
            }
        }
    }

    private var saveButtonTitle: String {
        switch saveState {
        case .idle: return "保存到相册"
        case .saving: return "保存中…"
        case .saved: return "已保存到相册"
        case .failed: return "重新保存"
        }
    }

    private func step(number: String, title: String, detail: String) -> some View {
        HStack(alignment: .top, spacing: 14) {
            badge(number)
            VStack(alignment: .leading, spacing: 6) {
                Text(title)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.white)
                Text(detail)
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(0.6))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func badge(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 13, weight: .bold, design: .rounded))
            .foregroundStyle(.black)
            .frame(width: 26, height: 26)
            .background(Color.white, in: Circle())
    }

    // MARK: - 快捷指令自动换壁纸

    private var autoSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Image(systemName: "wand.and.stars")
                    .foregroundStyle(.white)
                Text("自动换壁纸（息屏也能换）")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.white)
            }

            Text("pap.er 已经给「快捷指令」准备好动作，配置一次之后，到点自动随机挑一张新壁纸换上，不用解锁、息屏时也会运行。")
                .font(.system(size: 13))
                .foregroundStyle(.white.opacity(0.62))
                .fixedSize(horizontal: false, vertical: true)

            autoStep("在「设置 → 自动换壁纸」点「一键添加『pap.er 自动换壁纸』快捷指令」，在弹出的分享面板里选「快捷指令」并确认添加（内置了「随机壁纸 → 设置壁纸」两个动作；如果面板里没有「快捷指令」，选「存储到文件」，再到「文件」App 里点这个文件也能导入）")
            autoStep("想手动新建也可以：快捷指令里新建 → 添加操作「pap.er 随机壁纸」（可选来源 / 仅竖屏）→ 再添加系统操作「设置壁纸」")
            autoStep("打开导入好的快捷指令，给它添加「特定时间」触发条件：一条触发只能设一天里的一个时间点（重复选「每天」）；想一天换几次就给同一条快捷指令多加几条触发条件")
            autoStep("确认「运行前确认」已关闭，并在 ⓘ → 隐私 里打开「锁定时允许运行」")

            Button {
                openShortcutsApp()
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "square.stack.3d.up")
                    Text("打开快捷指令")
                        .font(.system(size: 14, weight: .semibold))
                }
                .foregroundStyle(.black)
                .padding(.horizontal, 16)
                .frame(height: 40)
                .background(Color.white, in: Capsule())
            }
            .buttonStyle(.plain)
            .padding(.top, 2)

            Text("说明：手机需保持开机；重启后要先解锁一次，之后的定时任务才会自动运行。")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.42))
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
    }

    private func autoStep(_ text: String) -> some View {
        HStack(alignment: .top, spacing: 8) {
            Circle()
                .fill(.white.opacity(0.5))
                .frame(width: 5, height: 5)
                .padding(.top, 6)
            Text(text)
                .font(.system(size: 13))
                .foregroundStyle(.white.opacity(0.75))
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func openShortcutsApp() {
        guard let url = URL(string: "shortcuts://") else { return }
        UIApplication.shared.open(url)
    }

    private var footnote: some View {
        Text("小提示：在相册里长按图片 →「用作墙纸」也可以直接进入系统墙纸编辑。")
            .font(.system(size: 12))
            .foregroundStyle(.white.opacity(0.4))
            .padding(.top, 4)
    }
}
