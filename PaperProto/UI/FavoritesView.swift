import SwiftUI
import Photos

struct FavoritesView: View {
    @EnvironmentObject private var library: LibraryStore

    @State private var shelf = "全部"
    @State private var query = ""
    @State private var selected=Set<String>()
    @State private var selecting=false
    @State private var batchMessage:String?
    @State private var similar = Set<String>()
    @State private var scanning = false
    private var shown: [PaperPhoto] {
        let items: [PaperPhoto]
        switch shelf {
        case "待换": items=library.photos("q:"+library.device+":")
        case "常用":
            let counts = library.rows("h:").reduce(into: [String:Int]()) { map, row in
                if let id = row.value.photo?.id { map[id, default: 0] += 1 }
            }
            items = library.photos("h:").sorted { counts[$0.id, default: 0] > counts[$1.id, default: 0] }
        case "今日精选": items=library.daily
        case "历史": items=library.photos("h:")
        case "最近删除": items=library.photos("f:",on:false)
        case "屏蔽": items=library.photos("b:")
        case "相似": items = library.favorites.filter { similar.contains($0.id) }
        case "本地": items=library.favorites.filter { $0.id.hasPrefix("local-") }
        case "全部": items=library.favorites
        default: items=library.members(String(shelf.dropFirst(4)))
        }
        guard !query.isEmpty else { return items }
        return items.filter { [$0.titleText,$0.creator ?? "",$0.resolutionText ?? "",$0.galleryName,$0.id].joined(separator:" ").localizedCaseInsensitiveContains(query) }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                ShelfHeader(shelf:$shelf)
                if selecting { batchActions }
                if shelf == "相似" && scanning {
                    ProgressView("正在检查已下载的收藏…").padding(.top, 60)
                } else if shown.isEmpty {
                    emptyState
                } else {
                    let columns = Masonry.split(shown)
                    HStack(alignment: .top, spacing: 10) {
                        ForEach(0..<2, id: \.self) { index in
                            LazyVStack(spacing: 10) {
                                ForEach(columns[index]) { photo in
                                    if selecting {
                                        WallpaperCell(photo:photo).allowsHitTesting(false)
                                            .overlay {
                                                Button {
                                                    if !selected.insert(photo.id).inserted {selected.remove(photo.id)}
                                                } label:{
                                                    Image(systemName:selected.contains(photo.id) ? "checkmark.circle.fill":"circle")
                                                        .font(.largeTitle).foregroundStyle(.white)
                                                        .frame(maxWidth:.infinity,maxHeight:.infinity)
                                                        .background(.black.opacity(selected.contains(photo.id) ? 0.4:0.12),in:RoundedRectangle(cornerRadius:14))
                                                }
                                            }
                                    }else{
                                        NavigationLink(value: photo) {WallpaperCell(photo: photo)}
                                            .buttonStyle(.plain)
                                            .contextMenu { LibraryOptions(photo:photo) }
                                    }
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 4)
                    .padding(.bottom, 24)
                }
            }
            .background(Lanyu.canvas.ignoresSafeArea())
            .navigationTitle("壁纸库")
            .onChange(of:shelf){_,_ in selected=[]}
            .task(id: shelf) {
                guard shelf == "相似" else { return }
                scanning = true
                let result = await ImageLoader.shared.similar(library.favorites)
                guard !Task.isCancelled else { return }
                similar = result
                scanning = false
            }
            .toolbar {Button(selecting ? "完成":"选择"){selecting.toggle();selected=[]}}
            .alert("批量操作",isPresented:Binding(get:{batchMessage != nil},set:{if !$0{batchMessage=nil}})) {
                Button("好",role:.cancel){}
            }message:{Text(batchMessage ?? "")}
            .searchable(text:$query,prompt:"标题、作者、分辨率")
            .navigationBarTitleDisplayMode(.large)
            .navigationDestination(for: PaperPhoto.self) { photo in
                WallpaperDetailView(photo: photo)
            }
        }
    }

    private var batchActions:some View {
        let items=shown.filter{selected.contains($0.id)}
        return HStack {
            Button("全选"){selected=Set(shown.map(\.id))}
            Spacer()
            Text("已选 \(items.count) 张").foregroundStyle(.secondary)
            Menu("操作") {
                Button("加入收藏"){batch(items,key:"f:",on:true)}
                Button("屏蔽"){batch(items,key:"b:",on:true)}
                Button("解除屏蔽"){batch(items,key:"b:",on:false)}
                Button("移至最近删除",role:.destructive){batch(items,key:"f:",on:false)}
                Button("保存到相册"){Task {await save(items)}}
                ForEach(library.groups,id:\.self){group in
                    Button("移至 "+group) {
                        if shelf.hasPrefix("夹 · ") {
                            for p in items{library.mark("m:\(shelf.dropFirst(4)):"+p.id,false,p,save:false)}
                        }
                        for p in items {library.mark("f:"+p.id,true,p,save:false)}
                        batch(items,key:"m:\(group):",on:true)
                    }
                }
            }.disabled(items.isEmpty)
        }.padding(.horizontal,16)
    }
    private func batch(_ photos:[PaperPhoto],key:String,on:Bool) {
        for p in photos{library.mark(key+p.id,on,p,save:false)}
        library.persist()
        selecting=false
        selected=[]
    }
    private func save(_ photos:[PaperPhoto]) async {
        let status=await PHPhotoLibrary.requestAuthorization(for:.addOnly)
        guard status == .authorized || status == .limited else {batchMessage="需要相册添加权限";return}
        var count=0
        for p in photos {
            guard let url=p.fullURL else {continue}
            do {
                let data=try await ImageLoader.shared.downloadData(for:url)
                try await PHPhotoLibrary.shared().performChanges {
                    PHAssetCreationRequest.forAsset().addResource(with:.photo,data:data,options:nil)
                }
                count+=1
            } catch {print("[岚屿] 批量保存失败 \(error.localizedDescription)")}
        }
        batchMessage="已保存 \(count) / \(photos.count) 张"
        selected=[]
        selecting=false
    }

    private var emptyState: some View {
        VStack(spacing: 14) {
            Image(systemName: "heart")
                .font(.system(size: 40, weight: .medium))
                .foregroundStyle(.tint)
            Text("暂无匹配的壁纸")
                .font(.headline)
                .foregroundStyle(Lanyu.muted)
            Text(shelf == "相似" ? "仅检查在本机有原图或缩略图的收藏。" : "轻点壁纸右上角的心形，把喜欢的照片留在这里。")
                .font(.footnote)
                .foregroundStyle(Lanyu.muted)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 40)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 150)
    }
}
