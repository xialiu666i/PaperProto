import SwiftUI

/// 只检查图库本身，不能把某个窄筛选的空结果当成图源故障。
@MainActor
final class SourceStatus: ObservableObject {
    static let shared = SourceStatus()
    @Published private(set) var available = Set<GallerySource>()
    @Published private(set) var checking = false
    private var checkedAt: Date?

    func check(force: Bool = false) async {
        guard !checking else { return }
        if !force, let checkedAt, Date().timeIntervalSince(checkedAt) < 600 { return }
        checkedAt = nil
        checking = true
        available.removeAll()
        defer { checking = false }
        await withTaskGroup(of: (GallerySource, Bool).self) { group in
            for source in GallerySource.allCases {
                group.addTask { (source, await Gallery.canReach(source)) }
            }
            for await (source, works) in group {
                if works { available.insert(source) }
                else if !Task.isCancelled { print("[岚屿] 本轮隐藏不可用图库 \(source.rawValue)") }
            }
        }
        if !Task.isCancelled { checkedAt = Date() }
    }
}

struct SourcePicker: View {
    @Environment(\.wallpaperPalette) private var palette
    @EnvironmentObject private var settings: SettingsStore
    @Environment(\.dismiss) private var dismiss
    @ObservedObject private var status = SourceStatus.shared
    let rotation: Bool
    @State private var selected: Set<GallerySource>
    @State private var follow: Bool

    init(rotation: Bool = false, selection: Set<GallerySource>?) {
        self.rotation = rotation
        _follow = State(initialValue: rotation && selection == nil)
        _selected = State(initialValue: selection ?? [])
    }

    private var chosen: Set<GallerySource> { selected.intersection(status.available) }

    var body: some View {
        NavigationStack {
            List {
                if rotation {
                    Toggle("跟随发现页", isOn: $follow)
                        .onChange(of: follow) { _, value in
                            if !value && selected.isEmpty { selected = settings.gallery.activeSources }
                        }
                }
                if !follow {
                    Section {
                        ForEach(GallerySource.allCases.filter(status.available.contains), id: \.self) { source in
                            Button {
                                if !selected.insert(source).inserted { selected.remove(source) }
                            } label: {
                                HStack {
                                    Label(source.rawValue, systemImage: source.icon)
                                        .foregroundStyle(.primary)
                                    Spacer()
                                    Image(systemName: selected.contains(source) ? "checkmark.circle.fill" : "circle")
                                        .foregroundStyle(selected.contains(source) ? palette.tint : Lanyu.muted)
                                }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .accessibilityAddTraits(selected.contains(source) ? .isSelected : [])
                        }
                    } header: {
                        HStack {
                            Text("可用图库")
                            Spacer()
                            Button(chosen == status.available ? "清空" : "全选") {
                                selected = chosen == status.available ? [] : status.available
                            }
                            .disabled(status.available.isEmpty)
                        }
                    } footer: {
                        Text(rotation ? "从勾选的图库随机轮换，沿用清晰度设置。" : "多选后交错展示。选择具体主题时仅检索 Wallhaven，切回「全部」恢复混搭。")
                    }
                    HStack {
                        if status.checking { ProgressView().controlSize(.small) }
                        Text(status.checking ? "正在检查图源…" : status.available.isEmpty ? "暂无可用图库" : "已选 \(chosen.count) 个图库")
                            .foregroundStyle(Lanyu.muted)
                        Spacer()
                        Button("重新检测") { Task { await status.check(force: true) } }
                            .disabled(status.checking)
                    }
                    .font(.footnote)
                }
            }
            .scrollContentBackground(.hidden)
            .background(Lanyu.canvas)
            .navigationTitle(rotation ? "轮换图库" : "混搭图库")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("完成") {
                        if rotation {
                            settings.autoSources = follow ? nil : chosen
                        } else {
                            var filter = settings.gallery
                            filter.sources = chosen
                            filter.topic = .all
                            filter.keyword=nil
                            filter.tint=nil
                            settings.gallery = filter
                        }
                        dismiss()
                    }
                    .disabled(!follow && (chosen.isEmpty || status.checking))
                }
            }
            .task(id: follow) {
                if !follow { await status.check() }
            }
        }
    }
}
