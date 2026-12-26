import SwiftUI
import PhotosUI
import CoreImage.CIFilterBuiltins

struct CloudSettings: View {
    var pairing:URL? = nil
    @ObservedObject private var cloud = CloudLibrary.shared
    @State private var address = ""
    @State private var user = ""
    @State private var name = ""
    @State private var password = ""
    @State private var auto = false
    @State private var backup = false
    @EnvironmentObject private var library: LibraryStore
    @State private var error = ""

    var body: some View {
        Form {
            Section("WebDAV / 岚屿服务") {
                TextField("HTTPS 目录地址", text:$address).keyboardType(.URL)
                TextField("账号",text:$user)
                SecureField(cloud.server.isEmpty ? "应用密码" : "留空沿用已保存的密码",text:$password)
                TextField("本机名称",text:$name)
                Toggle("自动同步",isOn:$auto)
                Toggle("同步本地原图",isOn:$backup)
            }.textInputAutocapitalization(.never).autocorrectionDisabled()
            Section {
                Button("保存并同步") {
                    do {
                        try cloud.configure(address:address,user:user,password:password,label:name,auto:auto,backup:backup)
                        error = ""
                        password = ""
                        Task { await cloud.sync() }
                    } catch { self.error = "请检查 HTTPS 地址、账号及应用密码" }
                }
                if cloud.busy { ProgressView() }
                if !error.isEmpty { Text(error).foregroundStyle(.red) }
                if !cloud.status.isEmpty { Text(cloud.status) }
                if let last = cloud.last { Text("上次同步 \(last.formatted())").foregroundStyle(.secondary) }
                if !cloud.server.isEmpty {
                    Button("断开连接",role:.destructive) {
                        cloud.disconnect()
                        address = ""
                        user = ""
                        password = ""
                        auto = false
                    }
                }
            } footer: {
                Text("首次连接会合并收藏、分组、屏蔽与历史。屏幕比例和自动化由本机管理。")
            }.disabled(cloud.busy)
            if !cloud.server.isEmpty {
                Section("扫码配对"){
                    DisclosureGroup("显示配置二维码"){
                        if let image=code {
                            Image(uiImage:image).interpolation(.none).resizable().scaledToFit()
                                .padding(18).background(.white,in:RoundedRectangle(cornerRadius:14))
                        }
                        Text("另一台设备扫码后确认地址并填写密码。").font(.caption)
                    }
                }
                Section("其他设备") {
                    ForEach(library.rows("d:").filter { $0.key != "d:"+library.device },id:\.key) { key,row in
                        VStack(alignment:.leading) {
                            Text(row.text)
                            Text(Date(timeIntervalSince1970:Double(row.at)/1000),style:.relative).font(.caption)
                            HStack {
                                if library.active("cap:" + key.dropFirst(2)) {
                                    Button("上一张") { cloud.send(key,action:"previous") }
                                    Button("下一张") { cloud.send(key,action:"next") }
                                } else {
                                    Text("仅接收待换队列").font(.caption)
                                }
                                Button("移除", role: .destructive) { library.mark(key, false) }
                                if let photo=row.photo, library.available(photo) {NavigationLink("查看",value:photo)}
                            }.buttonStyle(.borderless)
                        }
                    }
                }
            }
        }
        .navigationTitle("云端同步")
        .onAppear {
            address = cloud.server
            user = cloud.account
            name = cloud.name
            auto = cloud.automatic
            backup = cloud.images
            if let pairing, let values=URLComponents(url:pairing,resolvingAgainstBaseURL:false)?.queryItems {
                address=values.first{$0.name=="server"}?.value ?? ""
                user=values.first{$0.name=="user"}?.value ?? ""
                auto=false
                backup=false
                error="请核对扫码获取的服务器和账号，确认后输入应用密码。"
            }
        }
    }
    private var code:UIImage? {
        var link=URLComponents()
        link.scheme="lanyu-wallpaper"
        link.host="pair"
        link.queryItems=[URLQueryItem(name:"server",value:cloud.server), URLQueryItem(name:"user",value:cloud.account)]
        guard let text=link.string?.replacingOccurrences(of:"+",with:"%2B") else{return nil}
        let filter=CIFilter.qrCodeGenerator()
        filter.message=Data(text.utf8)
        guard let image=filter.outputImage,let cg=CIContext().createCGImage(image,from:image.extent) else {return nil}
        return UIImage(cgImage:cg)
    }
}

struct LibraryOptions: View {
    @EnvironmentObject private var library: LibraryStore
    let photo: PaperPhoto
    @EnvironmentObject private var settings: SettingsStore
    var body: some View {
        if let usage = library.usage(photo) { Text(usage) }
        Button(library.blocked(photo) ? "取消屏蔽" : "不感兴趣",systemImage:"eye.slash") {
            library.mark("b:"+photo.id,!library.blocked(photo),photo)
        }
        if photo.id.hasPrefix("wh-") {
            Button("查找相似作品",systemImage:"sparkle.magnifyingglass") {
                settings.gallery.keyword="like:"+photo.id.dropFirst(3)
            }
        }
        if let url=photo.fullURL,!url.isFileURL {
            Button("备份原图",systemImage:"square.and.arrow.down") {
                Task {
                    do {try await library.importPhoto(await ImageLoader.shared.downloadData(for:url))}
                    catch {library.failure="备份失败，请稍后重试"}
                }
            }
        }
        ForEach(library.rows("d:").filter{$0.key != "d:"+library.device},id:\.key) { key,row in
            Menu("发送到 "+row.text) {
                Button("加入待换队列") {CloudLibrary.shared.send(key,action:"queue",photo:photo)}
                if library.active("cap:" + key.dropFirst(2)) {
                    Button("远程设置") {CloudLibrary.shared.send(key,action:"set",photo:photo)}
                }
            }
        }
        ForEach(library.groups,id:\.self) { group in
            let selected = library.isFavorite(photo) && library.active("m:\(group):"+photo.id)
            if selected {
                Button("设为封面 · "+group,systemImage:"photo") {
                    library.mark("cover:"+group,true,text:photo.id)
                }
            }
            Button((selected ? "移出 " : "加入 ")+group,systemImage:selected ? "checkmark.circle":"folder.badge.plus") {
                library.assign(photo,group:group)
            }
        }
    }
}

struct ShelfHeader: View {
    @EnvironmentObject private var library: LibraryStore
    @EnvironmentObject private var settings: SettingsStore
    @Binding var shelf: String
    @State private var newGroup = false
    @State private var renaming:String?
    @State private var deleting=false
    @State private var name = ""
    @State private var picks: [PhotosPickerItem] = []
    @State private var importing = false
    @State private var failed = 0

    var body: some View {
        VStack(alignment:.leading,spacing:12) {
            ScrollView(.horizontal,showsIndicators:false) {
                HStack {
                    ForEach(["全部","今日精选","历史","常用","待换","本地","相似","屏蔽","最近删除"] + library.groups.map { "夹 · "+$0 },id:\.self) { item in
                        Button(item) { shelf = item }
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(shelf == item ? Color.primary : Color.secondary)
                            .padding(.horizontal,14).padding(.vertical,9)
                            .background(shelf == item ? Color.accentColor.opacity(0.23) : Lanyu.surface,in:Capsule())
                    }
                }
            }
            HStack {
                PhotosPicker(selection:$picks,maxSelectionCount:40,matching:.images) {
                    Label("导入",systemImage:"photo.badge.plus")
                }
                Button("新建",systemImage:"folder.badge.plus") { newGroup = true }
                if importing { ProgressView() }
                Spacer()
                if shelf.hasPrefix("夹 · ") {
                    let group = String(shelf.dropFirst(4))
                    Menu("管理") {
                        Button(library.active("r:"+group) ? "移出轮换" : "加入轮换") {
                            if !library.active("r:"+group) { settings.randomSource = .favorites }
                            library.mark("r:"+group,!library.active("r:"+group))
                        }
                        Button("重命名"){renaming=group;name=group;newGroup=true}
                        Button("删除分组",role:.destructive) {deleting=true}
                    }
                }
                if shelf == "历史" || shelf == "常用" {
                    NavigationLink("使用统计") { UsageView() }
                }
                if shelf=="历史", let last=library.photos("h:\(library.device):").dropFirst().first {
                    NavigationLink("上一张",value:last)
                }
            }.font(.subheadline.weight(.medium))
            if failed>0 { Text("\(failed) 张导入失败，请检查格式和大小").foregroundStyle(.red) }
            if let failure=library.failure { Text(failure).foregroundStyle(.red) }
        }
        .padding(.horizontal,16).padding(.vertical,10)
        .confirmationDialog("删除分组并保留全部收藏？",isPresented:$deleting,titleVisibility:.visible) {
            Button("删除",role:.destructive) {
                library.rename(String(shelf.dropFirst(4)),to:nil)
                shelf="全部"
            }
        }
        .alert(renaming == nil ? "新建收藏夹":"重命名收藏夹",isPresented:$newGroup) {
            TextField("名称",text:$name)
            Button("取消",role:.cancel) { name="";renaming=nil }
            Button("保存") {
                let group=name.trimmingCharacters(in:.whitespacesAndNewlines)
                if let old=renaming {library.rename(old,to:group)} else {library.mark("g:"+group,true)}
                renaming=nil
                shelf="夹 · "+group
                name=""
            }.disabled(name.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty || name.contains(":") || name.count>40 || library.groups.contains(name.trimmingCharacters(in:.whitespacesAndNewlines)))
        }
        .onChange(of:picks) { _,items in
            guard !items.isEmpty else {return}
            Task {
                importing=true
                failed=0
                for item in items {
                    do {
                        guard let data=try await item.loadTransferable(type:Data.self) else { failed+=1; continue }
                        try await library.importPhoto(data)
                    } catch { failed+=1 }
                }
                shelf="本地"
                importing=false
                picks=[]
            }
        }
    }
}

@MainActor
func displayPixels() -> CGSize {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    return (scenes.first { $0.activationState == .foregroundActive } ?? scenes.first)?.screen.nativeBounds.size ?? .zero
}

struct DiscoverFilters: View {
    @EnvironmentObject private var settings: SettingsStore
    @Environment(\.dismiss) private var dismiss
    @State var selection: GalleryFilter
    private let colors=["不限","黑色","白色","蓝色","绿色","红色","橙色","紫色"]
    private let codes=["","000000","ffffff","0066cc","339900","cc0000","ff9900","663399"]
    private let styles=["摄影","插画","极简","抽象","艺术","暗色","亮色","低亮度"]
    private let terms=["photography","illustration","minimalism","abstract","art","dark","light","low light"]
    var body: some View {
        NavigationStack {
            Form {
                Section("Wallhaven") {
                    TextField("搜索作品或关键词",text:Binding(get:{selection.keyword ?? ""},set:{selection.keyword=$0}))
                        .textInputAutocapitalization(.never)
                    Menu("选择风格") {
                        ForEach(styles.indices,id:\.self) { i in
                            Button(styles[i]) { selection.keyword=terms[i] }
                        }
                    }
                    Picker("颜色",selection:Binding(get:{selection.tint ?? ""},set:{selection.tint=$0})) {
                        ForEach(colors.indices,id:\.self) { i in Text(colors[i]).tag(codes[i]) }
                    }
                }
                Section("原图质量") {
                    Toggle("保留至少 90% 画面",isOn:Binding(get:{selection.fit ?? false},set:{selection.fit=$0}))
                    Toggle("无需放大即可铺满",isOn:Binding(get:{selection.native ?? false},set:{selection.native=$0}))
                    TextField("最小长边（像素）",value:$selection.minimum,format:.number.grouping(.never)).keyboardType(.numberPad)
                    HStack {
                        ForEach([2048,3840,5120,7680],id:\.self) { edge in
                            Button([2048:"2K",3840:"4K",5120:"5K",7680:"8K"][edge] ?? "") { selection.minimum=edge }.buttonStyle(.bordered)
                        }
                    }
                }
            }
            .navigationTitle("搜索与筛选")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement:.cancellationAction) {
                    Button("重置") {
                        selection.keyword=nil;selection.tint=nil;selection.minimum=nil
                        selection.fit=false;selection.native=false;selection.highResolution=false
                        settings.gallery=selection
                        dismiss()
                    }
                }
                ToolbarItem(placement:.confirmationAction) {
                    Button("应用") {
                        let size=displayPixels()
                        selection.screenWidth=Int(size.width)
                        selection.screenHeight=Int(size.height)
                        selection.highResolution=false
                        settings.gallery=selection
                        dismiss()
                    }
                }
            }
        }
    }
}

struct PlansView:View {
    @EnvironmentObject private var library:LibraryStore
    @EnvironmentObject private var settings:SettingsStore
    @State private var name=""
    @State private var message=""
    var body:some View {
        Form {
            Section("保存当前设置"){
                TextField("方案名称",text:$name)
                Button(library.active("p:"+name) ? "覆盖同名方案":"保存方案"){
                    do {
                        let data=try JSONEncoder().encode(RotationPlan(settings:settings))
                        library.mark("p:"+name.trimmingCharacters(in:.whitespacesAndNewlines),true,text:String(decoding:data,as:UTF8.self))
                        message="已保存"
                        name=""
                    } catch {message="保存失败"}
                }.disabled(name.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty || name.count>40)
            }
            Section {
                ForEach(library.rows("p:"),id:\.key){ key,row in
                    Button(String(key.dropFirst(2))){
                        do {
                            let plan=try JSONDecoder().decode(RotationPlan.self,from:Data(row.text.utf8))
                            try plan.apply(settings)
                            message="已应用 "+key.dropFirst(2)
                        } catch {message="方案格式不兼容"}
                    }
                    .swipeActions { Button("删除",role:.destructive){library.mark(key,false)} }
                }
            } header:{Text("点按应用，左滑删除")} footer:{Text("同步图库、关键词、清晰度和轮换规则。保留本机屏幕比例及自动化。")}
            if !message.isEmpty {Text(message)}
        }
        .navigationTitle("我的方案")
    }
}

private struct UsageView: View {
    @EnvironmentObject private var library: LibraryStore

    var body: some View {
        let history = library.rows("h:")
        let outputs = history.filter { $0.value.text == "output" }.count
        let days = Dictionary(grouping: history) { row in
            Calendar.current.startOfDay(for: Date(timeIntervalSince1970: Double(row.value.at) / 1000))
        }
        let authors = Dictionary(grouping: library.favorites.filter { $0.creator?.isEmpty == false }) { $0.creator ?? "" }
        List {
            Section("最近 \(history.count) 条记录") {
                LabeledContent("已设置", value: "\(history.count - outputs) 次")
                LabeledContent("快捷指令取图", value: "\(outputs) 次")
                LabeledContent("不同壁纸", value: "\(Set(history.compactMap { $0.value.photo?.id }).count) 张")
            }
            Section("按日期查看") {
                ForEach(days.keys.sorted(by: >), id: \.self) { day in
                    DisclosureGroup {
                        ForEach(days[day] ?? [], id: \.key) { _, row in
                            if let photo = row.photo, library.available(photo) {
                                NavigationLink(value: photo) {
                                    VStack(alignment: .leading) {
                                        Text(photo.titleText).lineLimit(1)
                                        Text(row.text == "output" ? "快捷指令取图" : "已设置").font(.caption).foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }
                    } label: {
                        LabeledContent(day.formatted(date: .abbreviated, time: .omitted), value: "\(days[day]?.count ?? 0) 次")
                    }
                }
            }
            Section("收藏作者") {
                ForEach(authors.keys.sorted { (authors[$0]?.count ?? 0) > (authors[$1]?.count ?? 0) }, id: \.self) { author in
                    DisclosureGroup {
                        ForEach(authors[author] ?? []) { photo in
                            NavigationLink(photo.titleText, value: photo)
                        }
                    } label: {
                        LabeledContent(author, value: "\(authors[author]?.count ?? 0) 张")
                    }
                }
            }
        }
        .navigationTitle("使用统计")
    }
}
