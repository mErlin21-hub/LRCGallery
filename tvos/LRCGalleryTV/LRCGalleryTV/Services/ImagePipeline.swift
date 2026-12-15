import UIKit

enum ImageTierKind: Sendable {
    case thumb
    case full
}

actor ImagePipeline {
    static let shared = ImagePipeline()

    private let session: URLSession
    private let thumbCache = NSCache<NSString, UIImage>()
    private let fullCache = NSCache<NSString, UIImage>()
    private var inFlight: [String: Task<UIImage?, Never>] = [:]

    init() {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = 20
        config.timeoutIntervalForResource = 90
        config.urlCache = URLCache(memoryCapacity: 32 * 1024 * 1024, diskCapacity: 512 * 1024 * 1024)
        self.session = URLSession(configuration: config)

        thumbCache.countLimit = 400
        thumbCache.totalCostLimit = 96 * 1024 * 1024

        fullCache.countLimit = 8
        fullCache.totalCostLimit = 220 * 1024 * 1024
    }

    func cachedImage(for url: URL, tier: ImageTierKind) -> UIImage? {
        let cache = tier == .full ? fullCache : thumbCache
        return cache.object(forKey: url.absoluteString as NSString)
    }

    func load(url: URL, tier: ImageTierKind, token: String?) async -> UIImage? {
        let key = url.absoluteString
        let cache = tier == .full ? fullCache : thumbCache
        if let existing = cache.object(forKey: key as NSString) {
            return existing
        }

        if let task = inFlight[key] {
            return await task.value
        }

        let session = self.session
        let task = Task<UIImage?, Never> {
            var req = URLRequest(url: url)
            if let token, !token.isEmpty {
                req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            }
            guard let (data, resp) = try? await session.data(for: req),
                  let http = resp as? HTTPURLResponse,
                  (200..<300).contains(http.statusCode),
                  let decoded = await Self.decodeImage(data) else {
                return nil
            }
            return decoded
        }

        inFlight[key] = task
        let image = await task.value
        inFlight[key] = nil

        if let image {
            let cost = Int(image.size.width * image.size.height * image.scale * image.scale * 4)
            cache.setObject(image, forKey: key as NSString, cost: max(cost, 1))
        }
        return image
    }

    func prefetch(urls: [URL], tier: ImageTierKind, token: String?) {
        for url in urls {
            if cachedImage(for: url, tier: tier) != nil { continue }
            Task {
                _ = await self.load(url: url, tier: tier, token: token)
            }
        }
    }

    func clearCaches() {
        thumbCache.removeAllObjects()
        fullCache.removeAllObjects()
    }

    private static func decodeImage(_ data: Data) async -> UIImage? {
        await Task.detached(priority: .userInitiated) {
            guard let raw = UIImage(data: data) else { return nil }
            return raw.preparingForDisplay() ?? raw
        }.value
    }
}
