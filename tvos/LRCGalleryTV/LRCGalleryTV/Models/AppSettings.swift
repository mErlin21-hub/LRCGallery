import Foundation
import Observation

@Observable
final class AppSettings {
    private enum Keys {
        static let serverURL = "lrcgallery.tv.serverURL"
        static let deviceToken = "lrcgallery.tv.deviceToken"
        static let photoSort = "lrcgallery.tv.photoSort"
        static let slideshowInterval = "lrcgallery.tv.slideshowInterval"
        static let slideshowTransition = "lrcgallery.tv.slideshowTransition"
        static let slideshowOrder = "lrcgallery.tv.slideshowOrder"
        static let slideshowOverlay = "lrcgallery.tv.slideshowOverlay"
    }

    private let defaults: UserDefaults

    var serverURLString: String {
        didSet { defaults.set(serverURLString, forKey: Keys.serverURL) }
    }

    var deviceToken: String? {
        didSet { defaults.set(deviceToken, forKey: Keys.deviceToken) }
    }

    var photoSort: PhotoSortOrder {
        didSet { defaults.set(photoSort.rawValue, forKey: Keys.photoSort) }
    }

    var slideshowInterval: SlideshowInterval {
        didSet { defaults.set(slideshowInterval.rawValue, forKey: Keys.slideshowInterval) }
    }

    var slideshowTransition: SlideshowTransition {
        didSet { defaults.set(slideshowTransition.rawValue, forKey: Keys.slideshowTransition) }
    }

    var slideshowOrder: SlideshowOrder {
        didSet { defaults.set(slideshowOrder.rawValue, forKey: Keys.slideshowOrder) }
    }

    var slideshowOverlay: SlideshowOverlay {
        didSet { defaults.set(slideshowOverlay.rawValue, forKey: Keys.slideshowOverlay) }
    }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        self.serverURLString = defaults.string(forKey: Keys.serverURL) ?? ""
        self.deviceToken = defaults.string(forKey: Keys.deviceToken)

        let rawSort = defaults.string(forKey: Keys.photoSort) ?? ""
        self.photoSort = PhotoSortOrder(rawValue: rawSort) ?? .dateDesc

        let rawInterval = defaults.integer(forKey: Keys.slideshowInterval)
        self.slideshowInterval = SlideshowInterval(rawValue: rawInterval) ?? .eight

        let rawTransition = defaults.string(forKey: Keys.slideshowTransition) ?? ""
        self.slideshowTransition = SlideshowTransition(rawValue: rawTransition) ?? .crossfade

        let rawOrder = defaults.string(forKey: Keys.slideshowOrder) ?? ""
        self.slideshowOrder = SlideshowOrder(rawValue: rawOrder) ?? .newestFirst

        let rawOverlay = defaults.string(forKey: Keys.slideshowOverlay) ?? ""
        self.slideshowOverlay = SlideshowOverlay(rawValue: rawOverlay) ?? .minimal
    }

    static func normalizeURL(_ raw: String) -> URL? {
        var trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        if !trimmed.contains("://") {
            trimmed = "http://\(trimmed)"
        }
        while trimmed.hasSuffix("/") && trimmed.count > 8 {
            trimmed.removeLast()
        }
        guard let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              let host = url.host,
              !host.isEmpty else {
            return nil
        }
        return url
    }

    var baseURL: URL? {
        Self.normalizeURL(serverURLString)
    }
}
