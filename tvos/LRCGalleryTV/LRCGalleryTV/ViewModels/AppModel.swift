import Foundation
import Observation

@Observable
@MainActor
final class AppModel {
    enum ConnectionState: Equatable {
        case setup
        case connecting
        case pairing(DeviceCodeResponse)
        case connected
        case error(String)
    }

    let settings = AppSettings()
    let api = APIClient()

    var connectionState: ConnectionState = .setup
    var totalPhotos: Int = 0
    var serverVersion: String = ""
    var authEnforced: Bool = false
    var currentUser: AuthUser?

    var folders: [FolderItem] = []
    var collections: [CollectionItem] = []
    var facets: FacetsResponse?

    var homeRecent: [PhotoSummary] = []
    var homeFavorites: [PhotoSummary] = []
    var homeFiveStars: [PhotoSummary] = []
    var isLoadingCatalog: Bool = false
    var isStartingShuffle: Bool = false

    var activeViewer: ViewerSession?
    var favoriteOverrides: [Int: Int] = [:]

    private var pairingTask: Task<Void, Never>?

    func bootstrapIfConfigured() async {
        guard settings.baseURL != nil else {
            connectionState = .setup
            return
        }
        await connect(urlString: settings.serverURLString)
    }

    func connect(urlString: String) async {
        pairingTask?.cancel()
        pairingTask = nil

        guard let baseURL = AppSettings.normalizeURL(urlString) else {
            connectionState = .error("Please enter a valid server URL, such as http://192.168.1.10:8090")
            return
        }

        settings.serverURLString = baseURL.absoluteString
        connectionState = .connecting

        do {
            let health = try await api.health(baseURL: baseURL)
            totalPhotos = health.totalPhotos
            serverVersion = health.version

            let status = try await api.authStatus(baseURL: baseURL, token: settings.deviceToken)
            authEnforced = status.authEnforced
            currentUser = status.user

            if status.authEnforced && status.user == nil {
                settings.deviceToken = nil
                try await startDevicePairing(baseURL: baseURL)
            } else {
                connectionState = .connected
                await loadCatalog()
            }
        } catch {
            connectionState = .error(error.localizedDescription)
        }
    }

    func restartPairing() async {
        guard let baseURL = settings.baseURL else {
            connectionState = .setup
            return
        }
        pairingTask?.cancel()
        pairingTask = nil
        connectionState = .connecting
        do {
            try await startDevicePairing(baseURL: baseURL)
        } catch {
            connectionState = .error(error.localizedDescription)
        }
    }

    func cancelPairing() {
        pairingTask?.cancel()
        pairingTask = nil
        connectionState = .setup
    }

    private func startDevicePairing(baseURL: URL) async throws {
        let code = try await api.requestDeviceCode(baseURL: baseURL, deviceName: "Apple TV")
        connectionState = .pairing(code)

        pairingTask = Task { [weak self] in
            guard let self else { return }
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                if Task.isCancelled { return }
                do {
                    let poll = try await api.pollDeviceCode(baseURL: baseURL, deviceCode: code.deviceCode)
                    switch poll.status {
                    case "approved":
                        if let token = poll.token {
                            settings.deviceToken = token
                            let status = try? await api.authStatus(baseURL: baseURL, token: token)
                            currentUser = status?.user
                            connectionState = .connected
                            await loadCatalog()
                            return
                        }
                    case "expired":
                        connectionState = .error("Pairing code expired. Request a new code to try again.")
                        return
                    default:
                        continue
                    }
                } catch {
                    // Keep polling silently on transient network hiccups
                    continue
                }
            }
        }
    }

    func loadCatalog() async {
        guard let baseURL = settings.baseURL else { return }
        let token = settings.deviceToken
        isLoadingCatalog = true
        defer { isLoadingCatalog = false }

        async let healthTask = try? api.health(baseURL: baseURL)
        async let foldersTask = try? api.listFolders(baseURL: baseURL, token: token)
        async let collectionsTask = try? api.listCollections(baseURL: baseURL, token: token)
        async let facetsTask = try? api.facets(baseURL: baseURL, token: token)
        async let recentTask = try? api.listPhotos(baseURL: baseURL, token: token, filter: PhotoFilter(), limit: 36)
        async let favTask = try? api.listPhotos(baseURL: baseURL, token: token, filter: PhotoFilter(favOnly: true), limit: 36)
        async let fiveStarTask = try? api.listPhotos(baseURL: baseURL, token: token, filter: PhotoFilter(minRating: 5), limit: 36)

        if let health = await healthTask {
            totalPhotos = health.totalPhotos
            serverVersion = health.version
        }
        if let f = await foldersTask {
            folders = f.filter { $0.photoCount > 0 }
        }
        if let c = await collectionsTask {
            collections = c.filter { $0.photoCount > 0 }
        }
        facets = await facetsTask
        if let r = await recentTask {
            homeRecent = r.items.filter { $0.pickFlag != -1 }
        }
        if let fav = await favTask {
            homeFavorites = fav.items.filter { $0.pickFlag != -1 }
        }
        if let five = await fiveStarTask {
            homeFiveStars = five.items.filter { $0.pickFlag != -1 }
        }
    }

    func disconnect() {
        pairingTask?.cancel()
        pairingTask = nil
        settings.deviceToken = nil
        currentUser = nil
        folders = []
        collections = []
        facets = nil
        homeRecent = []
        homeFavorites = []
        homeFiveStars = []
        favoriteOverrides = [:]
        activeViewer = nil
        connectionState = .setup
    }

    func mediaURL(for path: String) -> URL? {
        guard let baseURL = settings.baseURL else { return nil }
        let trimmed = path.hasPrefix("/") ? String(path.dropFirst()) : path
        return baseURL.appendingPathComponent(trimmed)
    }

    func isFavorited(_ photo: PhotoSummary) -> Bool {
        favCount(for: photo) > 0
    }

    func favCount(for photo: PhotoSummary) -> Int {
        favoriteOverrides[photo.id] ?? photo.familyFavCount
    }

    func toggleFavorite(photoId: Int) async -> Int? {
        guard let baseURL = settings.baseURL else { return nil }
        do {
            let res = try await api.toggleFavorite(baseURL: baseURL, token: settings.deviceToken, id: photoId)
            favoriteOverrides[photoId] = res.familyFavCount
            return res.familyFavCount
        } catch {
            return nil
        }
    }

    func startShuffledSlideshow(
        title: String,
        filter: PhotoFilter,
        fallbackPhotos: [PhotoSummary] = []
    ) async {
        guard !isStartingShuffle else { return }
        isStartingShuffle = true
        defer { isStartingShuffle = false }

        let fallbackVisible = fallbackPhotos.filter { $0.pickFlag != -1 }
        var shuffled: [PhotoSummary] = []

        if let baseURL = settings.baseURL,
           let page = try? await api.listPhotos(
               baseURL: baseURL,
               token: settings.deviceToken,
               filter: filter,
               cursor: nil,
               limit: 300,
               sort: "random"
           ) {
            shuffled = page.items.filter { $0.pickFlag != -1 }
        }

        if shuffled.isEmpty {
            shuffled = fallbackVisible.shuffled()
        }
        guard !shuffled.isEmpty else { return }

        activeViewer = ViewerSession(
            title: title,
            photos: shuffled,
            originalPhotos: fallbackVisible,
            initialIndex: 0,
            autoStartSlideshow: true,
            isShuffled: true,
            filter: filter,
            nextCursor: nil
        )
    }

    func openViewer(
        title: String,
        photos: [PhotoSummary],
        startIndex: Int = 0,
        autoStartSlideshow: Bool = false,
        filter: PhotoFilter? = nil,
        nextCursor: String? = nil
    ) {
        let visible = photos.filter { $0.pickFlag != -1 }
        guard !visible.isEmpty else { return }

        if autoStartSlideshow && settings.slideshowOrder == .shuffle {
            if let filter {
                Task {
                    await startShuffledSlideshow(title: title, filter: filter, fallbackPhotos: visible)
                }
                return
            }
        }

        var ordered = visible
        var targetIndex = max(0, min(startIndex, visible.count - 1))
        var shuffledNow = false

        if autoStartSlideshow {
            switch settings.slideshowOrder {
            case .newestFirst:
                break
            case .chronological:
                ordered = visible.reversed()
                targetIndex = 0
            case .shuffle:
                ordered = visible.shuffled()
                targetIndex = 0
                shuffledNow = true
            }
        }

        activeViewer = ViewerSession(
            title: title,
            photos: ordered,
            originalPhotos: visible,
            initialIndex: targetIndex,
            autoStartSlideshow: autoStartSlideshow,
            isShuffled: shuffledNow,
            filter: autoStartSlideshow && settings.slideshowOrder != .newestFirst ? nil : filter,
            nextCursor: autoStartSlideshow && settings.slideshowOrder != .newestFirst ? nil : nextCursor
        )
    }
}
