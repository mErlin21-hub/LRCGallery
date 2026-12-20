import SwiftUI

// MARK: - Server DTOs

struct HealthResponse: Codable, Sendable {
    let status: String
    let version: String
    let totalPhotos: Int
}

struct AuthUser: Codable, Sendable, Equatable {
    let id: Int
    let username: String
    let displayName: String
    let role: String
}

struct AuthStatusResponse: Codable, Sendable {
    let setupRequired: Bool
    let authEnforced: Bool
    let user: AuthUser?
}

struct DeviceCodeRequest: Codable, Sendable {
    let deviceName: String
}

struct DeviceCodeResponse: Codable, Sendable, Equatable {
    let deviceCode: String
    let userCode: String
    let expiresIn: Int
}

struct DevicePollRequest: Codable, Sendable {
    let deviceCode: String
}

struct DevicePollResponse: Codable, Sendable {
    let status: String
    let token: String?
    let role: String?
}

struct CollectionRef: Codable, Hashable, Sendable {
    let lrcId: String
    let name: String
    let isSmart: Bool
}

struct PhotoSummary: Codable, Identifiable, Hashable, Sendable {
    let id: Int
    let lrcUuid: String
    let contentRev: Int
    let metaRev: Int
    let capturedAt: Int64
    let width: Int
    let height: Int
    let aspectRatio: Double
    let thumbhash: String
    let dominantHex: String
    let rating: Int
    let pickFlag: Int
    let colorLabel: String?
    let familyFavCount: Int
    let thumbUrl: String
    let viewUrl: String
    let fullUrl: String?

    var capturedDate: Date {
        Date(timeIntervalSince1970: Double(capturedAt) / 1000.0)
    }
}

struct PhotoPageResponse: Codable, Sendable {
    let items: [PhotoSummary]
    let nextCursor: String?
}

struct PhotoDetail: Codable, Identifiable, Sendable {
    let id: Int
    let lrcUuid: String
    let contentRev: Int
    let metaRev: Int
    let capturedAt: Int64
    let capturedYear: Int
    let capturedYm: Int
    let width: Int
    let height: Int
    let aspectRatio: Double
    let thumbhash: String
    let dominantHex: String
    let rating: Int
    let pickFlag: Int
    let colorLabel: String?
    let familyFavCount: Int
    let folderId: Int?
    let folderPath: String?
    let folderName: String?
    let cameraMake: String?
    let cameraModel: String?
    let lens: String?
    let focalLengthMm: Double?
    let aperture: Double?
    let shutterSpeed: String?
    let iso: Int?
    let gpsLat: Double?
    let gpsLon: Double?
    let locationCity: String?
    let locationCountry: String?
    let filename: String
    let title: String?
    let caption: String?
    let fullLongEdge: Int
    let fileSizeFull: Int64
    let collections: [CollectionRef]
    let keywords: [String]
    let thumbUrl: String
    let viewUrl: String
    let fullUrl: String

    var capturedDate: Date {
        Date(timeIntervalSince1970: Double(capturedAt) / 1000.0)
    }

    var formattedDate: String {
        capturedDate.formatted(date: .abbreviated, time: .shortened)
    }

    var locationSummary: String? {
        let parts = [locationCity, locationCountry].compactMap { val -> String? in
            guard let trimmed = val?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty else {
                return nil
            }
            return trimmed
        }
        return parts.isEmpty ? nil : parts.joined(separator: ", ")
    }

    var exifSummary: String? {
        var parts: [String] = []
        if let camera = cameraModel?.trimmingCharacters(in: .whitespacesAndNewlines), !camera.isEmpty {
            parts.append(camera)
        }
        if let lensName = lens?.trimmingCharacters(in: .whitespacesAndNewlines), !lensName.isEmpty {
            parts.append(lensName)
        }
        if let focal = focalLengthMm, focal > 0 {
            parts.append("\(Int(focal.rounded()))mm")
        }
        if let f = aperture, f > 0 {
            if f.rounded() == f {
                parts.append(String(format: "f/%.0f", f))
            } else {
                parts.append(String(format: "f/%.1f", f))
            }
        }
        if let shutter = shutterSpeed?.trimmingCharacters(in: .whitespacesAndNewlines), !shutter.isEmpty {
            parts.append("\(shutter)s")
        }
        if let isoVal = iso, isoVal > 0 {
            parts.append("ISO \(isoVal)")
        }
        return parts.isEmpty ? nil : parts.joined(separator: "  ·  ")
    }
}

struct FolderItem: Codable, Identifiable, Hashable, Sendable {
    let id: Int
    let path: String
    let name: String
    let year: Int?
    let photoCount: Int
    let coverThumbUrl: String?
    let coverThumbhash: String?
}

struct CollectionItem: Codable, Identifiable, Hashable, Sendable {
    let id: Int
    let lrcId: String
    let name: String
    let isSmart: Bool
    let photoCount: Int
}

struct FacetBucket: Codable, Hashable, Sendable {
    let id: Int?
    let value: String
    let label: String
    let count: Int
}

struct FacetsResponse: Codable, Sendable {
    let total: Int
    let years: [FacetBucket]
    let folders: [FacetBucket]
    let collections: [FacetBucket]
    let cameras: [FacetBucket]
    let lenses: [FacetBucket]
    let ratings: [FacetBucket]
    let colorLabels: [FacetBucket]
    let keywords: [FacetBucket]
}

struct CurationFavoriteRequest: Codable, Sendable {
    let toggleFavorite: Bool
}

struct CurationUpdateResponse: Codable, Sendable {
    let id: Int
    let rating: Int
    let pickFlag: Int
    let colorLabel: String?
    let familyFavCount: Int
    let metaRev: Int
}

// MARK: - App Filter & Viewer Types

struct PhotoFilter: Hashable, Sendable {
    var folderId: Int?
    var collectionId: Int?
    var year: Int?
    var minRating: Int?
    var pickFlag: Int?
    var favOnly: Bool?
    var query: String?
}

enum PhotoSortOrder: String, CaseIterable, Identifiable, Sendable {
    case dateDesc = "date_desc"
    case dateAsc = "date_asc"
    case updatedDesc = "updated_desc"
    case ratingDesc = "rating_desc"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .dateDesc: return "Date Taken (Newest)"
        case .dateAsc: return "Date Taken (Oldest)"
        case .updatedDesc: return "Recently Updated"
        case .ratingDesc: return "Highest Rated"
        }
    }

    var shortLabel: String {
        switch self {
        case .dateDesc: return "Date: Newest"
        case .dateAsc: return "Date: Oldest"
        case .updatedDesc: return "Last Updated"
        case .ratingDesc: return "Top Rated"
        }
    }
}

enum SlideshowTransition: String, CaseIterable, Identifiable, Sendable {
    case crossfade
    case kenBurns
    case cut

    var id: String { rawValue }

    var label: String {
        switch self {
        case .crossfade: return "Crossfade (Exact Framing)"
        case .kenBurns: return "Ken Burns (Fill Screen)"
        case .cut: return "Cut (Instant)"
        }
    }

    var shortLabel: String {
        switch self {
        case .crossfade: return "Crossfade"
        case .kenBurns: return "Ken Burns"
        case .cut: return "Cut"
        }
    }
}

enum SlideshowOrder: String, CaseIterable, Identifiable, Sendable {
    case newestFirst
    case chronological
    case shuffle

    var id: String { rawValue }

    var label: String {
        switch self {
        case .newestFirst: return "Newest First"
        case .chronological: return "Chronological"
        case .shuffle: return "Shuffle"
        }
    }
}

enum SlideshowOverlay: String, CaseIterable, Identifiable, Sendable {
    case minimal
    case exif
    case off

    var id: String { rawValue }

    var label: String {
        switch self {
        case .minimal: return "Minimal"
        case .exif: return "Full EXIF"
        case .off: return "Off"
        }
    }
}

enum SlideshowInterval: Int, CaseIterable, Identifiable, Sendable {
    case five = 5
    case eight = 8
    case twelve = 12
    case twenty = 20

    var id: Int { rawValue }

    var label: String { "\(rawValue)s" }
}

struct ViewerSession: Identifiable, Sendable {
    let id = UUID()
    let title: String
    let photos: [PhotoSummary]
    let originalPhotos: [PhotoSummary]
    let initialIndex: Int
    let autoStartSlideshow: Bool
    let isShuffled: Bool
    let filter: PhotoFilter?
    let nextCursor: String?
}

// MARK: - Studio Palette

extension Color {
    static let studioBg = Color(red: 0.039, green: 0.039, blue: 0.047)        // #0A0A0C
    static let studioSurface = Color(red: 0.078, green: 0.078, blue: 0.098)   // #141419
    static let studioSurfaceHi = Color(red: 0.125, green: 0.125, blue: 0.155)
    static let studioAmber = Color(red: 0.961, green: 0.620, blue: 0.043)     // #F59E0B
    static let studioRose = Color(red: 0.957, green: 0.247, blue: 0.369)      // #F43F5E

    init(hex: String) {
        let cleaned = hex.trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        var int: UInt64 = 0
        Scanner(string: cleaned).scanHexInt64(&int)
        let r, g, b: Double
        if cleaned.count == 6 {
            r = Double((int >> 16) & 0xFF) / 255.0
            g = Double((int >> 8) & 0xFF) / 255.0
            b = Double(int & 0xFF) / 255.0
        } else {
            r = 0.08
            g = 0.08
            b = 0.10
        }
        self.init(red: r, green: g, blue: b)
    }
}
