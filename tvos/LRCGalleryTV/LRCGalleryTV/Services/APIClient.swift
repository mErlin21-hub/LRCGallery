import Foundation

enum APIClientError: LocalizedError {
    case invalidURL
    case httpError(Int, String)
    case decodingError(String)

    var errorDescription: String? {
        switch self {
        case .invalidURL:
            return "Invalid server URL. Example: http://192.168.1.10:8090"
        case let .httpError(code, msg):
            return msg.isEmpty ? "Server returned HTTP \(code)" : "HTTP \(code): \(msg)"
        case let .decodingError(msg):
            return "Unexpected server response: \(msg)"
        }
    }
}

actor APIClient {
    private let session: URLSession
    private let decoder: JSONDecoder
    private let encoder: JSONEncoder

    init() {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 60
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        self.session = URLSession(configuration: config)

        let dec = JSONDecoder()
        dec.keyDecodingStrategy = .convertFromSnakeCase
        self.decoder = dec

        let enc = JSONEncoder()
        enc.keyEncodingStrategy = .convertToSnakeCase
        self.encoder = enc
    }

    func resolveMediaURL(baseURL: URL, path: String) -> URL? {
        if let direct = URL(string: path), direct.scheme != nil {
            return direct
        }
        let cleaned = path.hasPrefix("/") ? String(path.dropFirst()) : path
        return baseURL.appendingPathComponent(cleaned)
    }

    private func send<Response: Decodable>(
        baseURL: URL,
        path: String,
        method: String = "GET",
        queryItems: [URLQueryItem] = [],
        bodyData: Data? = nil,
        token: String? = nil
    ) async throws -> Response {
        var components = URLComponents(url: baseURL.appendingPathComponent(path), resolvingAgainstBaseURL: false)
        if !queryItems.isEmpty {
            components?.queryItems = queryItems
        }
        guard let url = components?.url else {
            throw APIClientError.invalidURL
        }

        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData)
        req.httpMethod = method
        if let token, !token.isEmpty {
            req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        if let bodyData {
            req.httpBody = bodyData
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse else {
            throw APIClientError.httpError(0, "Non-HTTP response")
        }
        guard (200..<300).contains(http.statusCode) else {
            let text = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            throw APIClientError.httpError(http.statusCode, text)
        }

        do {
            return try decoder.decode(Response.self, from: data)
        } catch {
            throw APIClientError.decodingError(error.localizedDescription)
        }
    }

    func health(baseURL: URL) async throws -> HealthResponse {
        try await send(baseURL: baseURL, path: "api/v1/health")
    }

    func authStatus(baseURL: URL, token: String?) async throws -> AuthStatusResponse {
        try await send(baseURL: baseURL, path: "api/v1/auth/status", token: token)
    }

    func requestDeviceCode(baseURL: URL, deviceName: String) async throws -> DeviceCodeResponse {
        let data = try encoder.encode(DeviceCodeRequest(deviceName: deviceName))
        return try await send(
            baseURL: baseURL,
            path: "api/v1/auth/device/code",
            method: "POST",
            bodyData: data
        )
    }

    func pollDeviceCode(baseURL: URL, deviceCode: String) async throws -> DevicePollResponse {
        let data = try encoder.encode(DevicePollRequest(deviceCode: deviceCode))
        return try await send(
            baseURL: baseURL,
            path: "api/v1/auth/device/poll",
            method: "POST",
            bodyData: data
        )
    }

    func listFolders(baseURL: URL, token: String?) async throws -> [FolderItem] {
        try await send(baseURL: baseURL, path: "api/v1/folders", token: token)
    }

    func listCollections(baseURL: URL, token: String?) async throws -> [CollectionItem] {
        try await send(baseURL: baseURL, path: "api/v1/collections", token: token)
    }

    func facets(baseURL: URL, token: String?) async throws -> FacetsResponse {
        try await send(baseURL: baseURL, path: "api/v1/facets", token: token)
    }

    func listPhotos(
        baseURL: URL,
        token: String?,
        filter: PhotoFilter = PhotoFilter(),
        cursor: String? = nil,
        limit: Int = 100,
        sort: String? = nil
    ) async throws -> PhotoPageResponse {
        var items = [URLQueryItem(name: "limit", value: "\(limit)")]
        if let sort, !sort.isEmpty {
            items.append(URLQueryItem(name: "sort", value: sort))
        }
        if let cursor, !cursor.isEmpty {
            items.append(URLQueryItem(name: "cursor", value: cursor))
        }
        if let folderId = filter.folderId {
            items.append(URLQueryItem(name: "folder_id", value: "\(folderId)"))
        }
        if let collectionId = filter.collectionId {
            items.append(URLQueryItem(name: "collection_id", value: "\(collectionId)"))
        }
        if let year = filter.year {
            items.append(URLQueryItem(name: "year", value: "\(year)"))
        }
        if let minRating = filter.minRating {
            items.append(URLQueryItem(name: "min_rating", value: "\(minRating)"))
        }
        if let pickFlag = filter.pickFlag {
            items.append(URLQueryItem(name: "pick_flag", value: "\(pickFlag)"))
        }
        if filter.favOnly == true {
            items.append(URLQueryItem(name: "fav_only", value: "true"))
        }
        if let q = filter.query?.trimmingCharacters(in: .whitespacesAndNewlines), !q.isEmpty {
            items.append(URLQueryItem(name: "q", value: q))
        }
        return try await send(baseURL: baseURL, path: "api/v1/photos", queryItems: items, token: token)
    }

    func getPhoto(baseURL: URL, token: String?, id: Int) async throws -> PhotoDetail {
        try await send(baseURL: baseURL, path: "api/v1/photos/\(id)", token: token)
    }

    func toggleFavorite(baseURL: URL, token: String?, id: Int) async throws -> CurationUpdateResponse {
        let data = try encoder.encode(CurationFavoriteRequest(toggleFavorite: true))
        return try await send(
            baseURL: baseURL,
            path: "api/v1/photos/\(id)/curation",
            method: "PATCH",
            bodyData: data,
            token: token
        )
    }
}
