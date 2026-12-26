import AppIntents
import SwiftUI
import WidgetKit

struct Entry: TimelineEntry { let date: Date }
struct Provider: TimelineProvider {
    func placeholder(in context: Context) -> Entry { Entry(date:.now) }
    func getSnapshot(in context: Context, completion: @escaping (Entry) -> Void) {
        completion(placeholder(in:context))
    }
    func getTimeline(in context: Context, completion: @escaping (Timeline<Entry>) -> Void) {
        completion(Timeline(entries:[placeholder(in:context)],policy:.never))
    }
}

struct ShelfWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind:"com.xialiu.PaperProto.shelf",provider:Provider()) { _ in
            QuickView().containerBackground(for:.widget) {
                LinearGradient(colors:[Color(red:0.12,green:0.19,blue:0.23),Color.black],
                               startPoint:.topLeading,endPoint:.bottomTrailing)
            }
        }
        .configurationDisplayName("岚屿 · 壁纸库")
        .description("随机预览一张壁纸，或打开收藏。")
        .supportedFamilies([.systemSmall,.systemMedium,.accessoryCircular,.accessoryRectangular])
    }
}

struct QuickView: View {
    @Environment(\.widgetFamily) var family
    var body: some View {
        Group {
            if family == .accessoryCircular {
                Image(systemName:"photo.on.rectangle.angled").widgetAccentable()
            } else if family == .accessoryRectangular {
                Label("岚屿 · 随机预览",systemImage:"shuffle")
            } else {
                VStack(alignment:.leading,spacing:10) {
                    Label("岚屿",systemImage:"mountain.2.fill").font(.title2.bold())
                        .foregroundStyle(Color(red:0.84,green:1,blue:0.16))
                    Spacer()
                    Label("随机预览",systemImage:"shuffle").font(.headline)
                    Link(destination:URL(string:"lanyu-wallpaper://library")!) {
                        Label("壁纸库",systemImage:"heart").font(.subheadline)
                    }
                }
                .foregroundStyle(.white)
                .frame(maxWidth:.infinity,alignment:.leading)
            }
        }.widgetURL(URL(string:"lanyu-wallpaper://random"))
    }
}

struct LibraryControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind:"com.xialiu.PaperProto.library") {
            ControlWidgetButton(action:OpenLibraryIntent()) {
                Label("岚屿壁纸库",systemImage:"photo.stack")
            }
        }
        .displayName("打开岚屿壁纸库")
    }
}

@main
struct LanyuWidgets: WidgetBundle {
    var body: some Widget { ShelfWidget(); LibraryControl() }
}
