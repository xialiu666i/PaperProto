import UIKit
import Security
import CryptoKit

private final class NoRedirect: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

@MainActor
final class CloudLibrary: ObservableObject {
    static let shared = CloudLibrary()
    private let defaults = UserDefaults.standard
    private let key: [String:Any] = [kSecClass as String:kSecClassGenericPassword,
        kSecAttrService as String:"com.xialiu.PaperProto.sync",kSecAttrAccount as String:"library"]
    private let session = URLSession(configuration:.ephemeral, delegate:NoRedirect(), delegateQueue:nil)
    @Published private(set) var status = ""
    @Published private(set) var busy = false
    @Published private(set) var server = UserDefaults.standard.string(forKey:"cloud.server") ?? ""
    var account: String { defaults.string(forKey:"cloud.account") ?? "" }
    var name: String { defaults.string(forKey:"cloud.name") ?? "iPhone" }
    var automatic: Bool { defaults.bool(forKey:"cloud.auto") }
    var images: Bool {defaults.bool(forKey:"cloud.images")}
    var last: Date? { defaults.object(forKey:"cloud.last") as? Date }
    private var pending: Task<Void,Never>?
    private var again = false

    func configure(address: String, user: String, password: String, label: String, auto: Bool, backup:Bool) throws {
        guard let url = URL(string:address), url.scheme == "https", url.host != nil,
              url.user == nil, url.password == nil, url.query == nil, url.fragment == nil,
              !user.isEmpty, !user.contains(":"), !password.isEmpty || (server == address && user == account) else {
            throw URLError(.badURL)
        }
        if !password.isEmpty {
            let attributes = [kSecValueData as String:Data(password.utf8), kSecAttrAccessible as String:kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly] as [String:Any]
            var result = SecItemUpdate(key as CFDictionary,attributes as CFDictionary)
            if result == errSecItemNotFound { result = SecItemAdd(key.merging(attributes) { $1 } as CFDictionary,nil) }
            guard result == errSecSuccess else { throw URLError(.userAuthenticationRequired) }
        }
        server = address
        defaults.set(server,forKey:"cloud.server")
        defaults.set(user,forKey:"cloud.account")
        defaults.set(label.isEmpty ? "iPhone" : label,forKey:"cloud.name")
        defaults.set(auto,forKey:"cloud.auto")
        defaults.set(backup,forKey:"cloud.images")
    }

    func disconnect() {
        pending?.cancel()
        SecItemDelete(key as CFDictionary)
        for key in ["server","account","auto","last","name","images"] { defaults.removeObject(forKey:"cloud."+key) }
        server = ""
        status = ""
    }

    func schedule() {
        guard automatic, !server.isEmpty else { return }
        if busy { again=true; return }
        pending?.cancel()
        pending = Task {
            try? await Task.sleep(for:.milliseconds(1200))
            if !Task.isCancelled { await sync() }
        }
    }

    func send(_ key:String,action:String,photo: PaperPhoto? = nil) {
        guard !server.isEmpty else {status="请先连接同步服务";return}
        guard images || photo?.id.hasPrefix("local-") != true else {status="请先开启本地原图同步";return}
        let type=action=="queue" ? "q":"c"
        LibraryStore.shared.mark("\(type):\(key.dropFirst(2)):\(UUID())",true,photo,text:action)
        if busy {again=true} else {Task {await sync()}}
    }

    func sync() async {
        guard !busy, let base = URL(string:server), base.scheme == "https" else { return }
        busy = true
        defer {
            busy = false
            if again {
                again=false
                Task {await sync()}
            }
        }
        do {
            var item: CFTypeRef?
            let query = key.merging([kSecReturnData as String:true]) { $1 }
            guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
                  let bytes = item as? Data, let password = String(data:bytes,encoding:.utf8) else {
                throw URLError(.userAuthenticationRequired)
            }
            let library = LibraryStore.shared
            let current = library.photos("h:\(library.device):").first
            let share = images || current?.id.hasPrefix("local-") != true
            library.mark("d:" + library.device, true, share ? current : nil, text: name, save: false)
            // iOS 通过系统快捷指令取图，只向其他设备公布待换队列。
            library.mark("cap:" + library.device, false, text: "ios", save: false)
            var get = URLRequest(url:base.appending(path:"lanyu-v1.json"),timeoutInterval:30)
            let auth = Data((account+":"+password).utf8).base64EncodedString()
            get.setValue("Basic "+auth,forHTTPHeaderField:"Authorization")
            for _ in 0..<3 {
                let (data, response) = try await session.data(for:get)
                guard let http=response as? HTTPURLResponse else { throw URLError(.badServerResponse) }
                var put=get
                var remote=LibraryDocument()
                if http.statusCode == 404 {
                    put.setValue("*",forHTTPHeaderField:"If-None-Match")
                } else {
                    guard http.statusCode == 200, data.count <= 16<<20, let tag=http.value(forHTTPHeaderField:"ETag") else {
                        status="读取失败 HTTP \(http.statusCode)，请检查目录和 ETag"
                        return
                    }
                    remote=try JSONDecoder().decode(LibraryDocument.self,from:data)
                    try library.merge(remote)
                    put.setValue(tag,forHTTPHeaderField:"If-Match")
                }
                var doc=library.document
                let known=Set(remote.records.values.compactMap { $0.photo?.id })
                var done=Set<String>()
                var restored = false
                for (key,row) in doc.records {
                    guard let photo=row.photo,photo.id.hasPrefix("local-"),let file=photo.fullURL,file.isFileURL else {continue}
                    if !images {
                        doc.records[key]=remote.records[key]
                        continue
                    }
                    if !done.insert(photo.id).inserted {continue}
                    let hash=String(photo.id.dropFirst(6))
                    var request=get
                    request.url=base.appending(path:"image-\(hash).jpg")
                    if FileManager.default.fileExists(atPath:file.path) {
                        if known.contains(photo.id) {continue}
                        request.httpMethod="PUT"
                        request.setValue("*",forHTTPHeaderField:"If-None-Match")
                        let (_,result)=try await session.upload(for:request,fromFile:file)
                        let code=(result as? HTTPURLResponse)?.statusCode ?? 0
                        guard (200..<300).contains(code) || code==412 else {throw URLError(.cannotWriteToFile)}
                    } else if known.contains(photo.id) {
                        let (temp,result)=try await session.download(for:request)
                        guard (result as? HTTPURLResponse)?.statusCode==200,
                              (try temp.resourceValues(forKeys:[.fileSizeKey]).fileSize ?? Int.max)<=64<<20 else {throw URLError(.badServerResponse)}
                        let valid=try await Task.detached {
                            SHA256.hash(data:try Data(contentsOf:temp,options:.mappedIfSafe)).map { String(format:"%02x",$0) }.joined()==hash
                        }.value
                        guard valid else {throw URLError(.cannotDecodeContentData)}
                        try FileManager.default.createDirectory(at:file.deletingLastPathComponent(),withIntermediateDirectories:true)
                        if !FileManager.default.fileExists(atPath: file.path) {
                            try FileManager.default.moveItem(at: temp, to: file)
                            restored = true
                        }
                    }
                }
                if restored {
                    library.refresh()
                    print("[岚屿] 原图校验并恢复完成")
                }
                put.httpMethod="PUT"
                put.setValue("application/json",forHTTPHeaderField:"Content-Type")
                put.httpBody=try JSONEncoder().encode(doc)
                let (_,result)=try await session.data(for:put)
                let code=(result as? HTTPURLResponse)?.statusCode ?? 0
                if code == 412 { print("[岚屿] 云端版本冲突，重新合并"); continue }
                guard (200..<300).contains(code) else { status="上传失败 HTTP \(code)"; return }
                defaults.set(Date(),forKey:"cloud.last")
                status="同步完成"
                return
            }
            status="多设备正在写入，稍后再试"
        } catch {
            status="同步失败 · \(error.localizedDescription)"
            print("[岚屿] 同步失败 \((error as NSError).code)")
        }
    }
}
