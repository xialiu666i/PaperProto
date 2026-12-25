import Foundation

enum PaperAPIError: LocalizedError {
    case http(Int)
    case server(String)
    case decoding
    case invalidURL

    var errorDescription: String? {
        switch self {
        case .http(let code):
            return "网络请求失败（HTTP \(code)）"
        case .server(let message):
            return message
        case .decoding:
            return "数据解析失败"
        case .invalidURL:
            return "无效的地址"
        }
    }
}

/// 摄影图库的主备线路共用查询结构，栏目名和 ID 各自独立。
actor PaperAPI {
    static let shared = PaperAPI()

    private let endpoints = [
        URL(string: "https://api.paperapp.net/graphql")!,
        URL(string: "https://paper.nsns.in/graphql")!
    ]

    private let session: URLSession
    private let listsCacheKey = "paper.lists.cache.v1"
    private var cachedLists: [PaperList]?

    private init() {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = 20
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        session = URLSession(configuration: config)
    }

    // MARK: - Queries

    func lists() async throws -> [PaperList] {
        if let cachedLists { return cachedLists }
        struct DataBox: Decodable { let lists: [PaperList] }
        let box: DataBox = try await request(
            query: "query Lists { lists { id name type link position description } }",
            as: DataBox.self
        )
        cachedLists = box.lists
        if let encoded = try? JSONEncoder().encode(box.lists) {
            UserDefaults.standard.set(encoded, forKey: listsCacheKey)
        }
        return box.lists
    }

    /// 按栏目名解析栏目 ID（接口变动时也能跟着走）
    func listID(named name: String) async -> String? {
        if let lists = try? await lists() {
            return Self.match(name, in: lists)
        }
        if let data = UserDefaults.standard.data(forKey: listsCacheKey),
           let lists = try? JSONDecoder().decode([PaperList].self, from: data) {
            return Self.match(name, in: lists)
        }
        return nil
    }

    private static func match(_ name: String, in lists: [PaperList]) -> String? {
        let alias = ["Discover": "Explore", "Latest": "Newest", "Portrait": "Vertical"][name]
        return lists.first { $0.name.caseInsensitiveCompare(name) == .orderedSame || $0.name == alias }?.id
    }

    func photos(listID: String, after: String? = nil, filters: [String: String]? = nil) async throws -> PhotoPage {
        struct DataBox: Decodable {
            struct PhotosBox: Decodable {
                let after: String?
                let entries: [PaperPhoto]
            }
            let photos: PhotosBox
        }
        let query = """
        query Photos($after: String, $listId: ID, $filters: PhotosFiltersInput) {
          photos(after: $after, listId: $listId, filters: $filters) {
            after
            entries {
              id
              type
              color
              blurHash
              creator
              urls { full raw thumb small wp }
              width
              height
              link
              linkable
              heading
            }
          }
        }
        """
        var variables: [String: Any] = ["listId": listID]
        if let after { variables["after"] = after }
        if let filters { variables["filters"] = filters }
        let box: DataBox = try await request(query: query, variables: variables, as: DataBox.self)
        return PhotoPage(entries: box.photos.entries, after: box.photos.after)
    }

    func randomPhotos(count: Int = 1) async throws -> [PaperPhoto] {
        struct DataBox: Decodable { let randomPhotos: [PaperPhoto] }
        let query = """
        query RandomPhotos($count: Int) {
          randomPhotos(count: $count) {
            id
            type
            color
            blurHash
            creator
            urls { full raw thumb small wp }
            width
            height
            link
            linkable
            heading
          }
        }
        """
        let box: DataBox = try await request(query: query, variables: ["count": count], as: DataBox.self)
        return box.randomPhotos
    }

    // MARK: - Transport

    private struct GraphQLEnvelope<T: Decodable>: Decodable {
        struct ErrorEntry: Decodable { let message: String? }
        let data: T?
        let errors: [ErrorEntry]?
    }

    /// 依次尝试主服务器、备用服务器
    private func request<T: Decodable>(query: String, variables: [String: Any] = [:], as type: T.Type) async throws -> T {
        var lastError: Error = PaperAPIError.invalidURL
        for (index, endpoint) in endpoints.enumerated() {
            try Task.checkCancellation()
            var variables = variables
            // 主备图库的同一栏目使用不同编号，重试时要和线路一起切换。
            if let id = variables["listId"] as? String {
                let aliases = [PaperLists.discover: "2244936390884196352", PaperLists.latest: "2416408299759992832"]
                if index == 1, let alternate = aliases[id] {
                    variables["listId"] = alternate
                } else if index == 0, let primary = aliases.first(where: { $0.value == id }) {
                    variables["listId"] = primary.key
                }
            }
            do {
                return try await request(endpoint: endpoint, query: query, variables: variables, as: type)
            } catch {
                if Task.isCancelled { throw CancellationError() }
                print("[岚屿] 摄影线路请求失败 \(error.localizedDescription)")
                lastError = error
            }
        }
        throw lastError
    }

    private func request<T: Decodable>(endpoint: URL, query: String, variables: [String: Any], as type: T.Type) async throws -> T {
        var urlRequest = URLRequest(url: endpoint)
        urlRequest.httpMethod = "POST"
        urlRequest.setValue("application/json", forHTTPHeaderField: "Content-Type")
        urlRequest.setValue("Lanyu-iOS/0.1", forHTTPHeaderField: "User-Agent")
        let body: [String: Any] = ["query": query, "variables": variables]
        urlRequest.httpBody = try JSONSerialization.data(withJSONObject: body)

        let (data, response) = try await session.data(for: urlRequest)
        if let http = response as? HTTPURLResponse, !(200..<300).contains(http.statusCode) {
            throw PaperAPIError.http(http.statusCode)
        }
        let envelope: GraphQLEnvelope<T>
        do {
            envelope = try JSONDecoder().decode(GraphQLEnvelope<T>.self, from: data)
        } catch {
            throw PaperAPIError.decoding
        }
        if let message = envelope.errors?.first?.message, !message.isEmpty {
            throw PaperAPIError.server(message)
        }
        guard let payload = envelope.data else { throw PaperAPIError.decoding }
        return payload
    }
}
