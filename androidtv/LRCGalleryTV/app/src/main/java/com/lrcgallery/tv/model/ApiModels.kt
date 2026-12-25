package com.lrcgallery.tv.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID
import kotlin.math.abs
import kotlin.math.roundToInt

// MARK: - Server DTOs

@Serializable
data class HealthResponse(
    val status: String,
    val version: String,
    @SerialName("total_photos") val totalPhotos: Int,
)

@Serializable
data class AuthUser(
    val id: Int,
    val username: String,
    @SerialName("display_name") val displayName: String,
    val role: String,
)

@Serializable
data class AuthStatusResponse(
    @SerialName("setup_required") val setupRequired: Boolean,
    @SerialName("auth_enforced") val authEnforced: Boolean,
    val user: AuthUser? = null,
)

@Serializable
data class DeviceCodeRequest(
    @SerialName("device_name") val deviceName: String,
)

@Serializable
data class DeviceCodeResponse(
    @SerialName("device_code") val deviceCode: String,
    @SerialName("user_code") val userCode: String,
    @SerialName("expires_in") val expiresIn: Int,
)

@Serializable
data class DevicePollRequest(
    @SerialName("device_code") val deviceCode: String,
)

@Serializable
data class DevicePollResponse(
    val status: String,
    val token: String? = null,
    val role: String? = null,
)

@Serializable
data class CollectionRef(
    @SerialName("lrc_id") val lrcId: String,
    val name: String,
    @SerialName("is_smart") val isSmart: Boolean,
)

@Serializable
data class PhotoSummary(
    val id: Int,
    @SerialName("lrc_uuid") val lrcUuid: String,
    @SerialName("content_rev") val contentRev: Int,
    @SerialName("meta_rev") val metaRev: Int,
    @SerialName("captured_at") val capturedAt: Long,
    val width: Int,
    val height: Int,
    @SerialName("aspect_ratio") val aspectRatio: Double,
    val thumbhash: String = "",
    @SerialName("dominant_hex") val dominantHex: String = "#141419",
    val rating: Int = 0,
    @SerialName("pick_flag") val pickFlag: Int = 0,
    @SerialName("color_label") val colorLabel: String? = null,
    @SerialName("family_fav_count") val familyFavCount: Int = 0,
    @SerialName("thumb_url") val thumbUrl: String,
    @SerialName("view_url") val viewUrl: String,
    @SerialName("full_url") val fullUrl: String? = null,
)

@Serializable
data class PhotoPageResponse(
    val items: List<PhotoSummary>,
    @SerialName("next_cursor") val nextCursor: String? = null,
)

@Serializable
data class PhotoDetail(
    val id: Int,
    @SerialName("lrc_uuid") val lrcUuid: String,
    @SerialName("content_rev") val contentRev: Int,
    @SerialName("meta_rev") val metaRev: Int,
    @SerialName("captured_at") val capturedAt: Long,
    @SerialName("captured_year") val capturedYear: Int,
    @SerialName("captured_ym") val capturedYm: Int,
    val width: Int,
    val height: Int,
    @SerialName("aspect_ratio") val aspectRatio: Double,
    val thumbhash: String = "",
    @SerialName("dominant_hex") val dominantHex: String = "#141419",
    val rating: Int = 0,
    @SerialName("pick_flag") val pickFlag: Int = 0,
    @SerialName("color_label") val colorLabel: String? = null,
    @SerialName("family_fav_count") val familyFavCount: Int = 0,
    @SerialName("folder_id") val folderId: Int? = null,
    @SerialName("folder_path") val folderPath: String? = null,
    @SerialName("folder_name") val folderName: String? = null,
    @SerialName("camera_make") val cameraMake: String? = null,
    @SerialName("camera_model") val cameraModel: String? = null,
    val lens: String? = null,
    @SerialName("focal_length_mm") val focalLengthMm: Double? = null,
    val aperture: Double? = null,
    @SerialName("shutter_speed") val shutterSpeed: String? = null,
    val iso: Int? = null,
    @SerialName("gps_lat") val gpsLat: Double? = null,
    @SerialName("gps_lon") val gpsLon: Double? = null,
    @SerialName("location_city") val locationCity: String? = null,
    @SerialName("location_country") val locationCountry: String? = null,
    val filename: String = "",
    val title: String? = null,
    val caption: String? = null,
    @SerialName("full_long_edge") val fullLongEdge: Int = 0,
    @SerialName("file_size_full") val fileSizeFull: Long = 0,
    val collections: List<CollectionRef> = emptyList(),
    val keywords: List<String> = emptyList(),
    @SerialName("thumb_url") val thumbUrl: String,
    @SerialName("view_url") val viewUrl: String,
    @SerialName("full_url") val fullUrl: String,
) {
    fun formattedDate(): String {
        if (capturedAt <= 0L) return ""
        val formatter = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT, Locale.getDefault())
        return formatter.format(Date(capturedAt))
    }

    fun locationSummary(): String? {
        val parts = listOfNotNull(locationCity, locationCountry)
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        return if (parts.isEmpty()) null else parts.joinToString(", ")
    }

    fun exifSummary(): String? {
        val parts = mutableListOf<String>()
        cameraModel?.trim()?.takeIf { it.isNotEmpty() }?.let { parts.add(it) }
        lens?.trim()?.takeIf { it.isNotEmpty() }?.let { parts.add(it) }
        focalLengthMm?.takeIf { it > 0.0 }?.let { parts.add("${it.roundToInt()}mm") }
        aperture?.takeIf { it > 0.0 }?.let { f ->
            val formatted = if (abs(f - f.roundToInt()) < 0.05) {
                "f/${f.roundToInt()}"
            } else {
                String.format(Locale.US, "f/%.1f", f)
            }
            parts.add(formatted)
        }
        shutterSpeed?.trim()?.takeIf { it.isNotEmpty() }?.let { parts.add("${it}s") }
        iso?.takeIf { it > 0 }?.let { parts.add("ISO $it") }
        return if (parts.isEmpty()) null else parts.joinToString("  ·  ")
    }
}

@Serializable
data class FolderItem(
    val id: Int,
    val path: String,
    val name: String,
    val year: Int? = null,
    @SerialName("photo_count") val photoCount: Int,
    @SerialName("cover_thumb_url") val coverThumbUrl: String? = null,
    @SerialName("cover_thumbhash") val coverThumbhash: String? = null,
)

@Serializable
data class CollectionItem(
    val id: Int,
    @SerialName("lrc_id") val lrcId: String,
    val name: String,
    @SerialName("is_smart") val isSmart: Boolean,
    @SerialName("photo_count") val photoCount: Int,
)

@Serializable
data class CurationFavoriteRequest(
    @SerialName("toggle_favorite") val toggleFavorite: Boolean,
)

@Serializable
data class CurationUpdateResponse(
    val id: Int,
    val rating: Int,
    @SerialName("pick_flag") val pickFlag: Int,
    @SerialName("color_label") val colorLabel: String? = null,
    @SerialName("family_fav_count") val familyFavCount: Int,
    @SerialName("meta_rev") val metaRev: Int,
)

// MARK: - App Filter & Viewer Types

data class PhotoFilter(
    val folderId: Int? = null,
    val collectionId: Int? = null,
    val year: Int? = null,
    val minRating: Int? = null,
    val pickFlag: Int? = null,
    val favOnly: Boolean? = null,
    val query: String? = null,
)

enum class PhotoSortOrder(
    val apiValue: String,
    val label: String,
    val shortLabel: String,
) {
    DATE_DESC("date_desc", "Date Taken (Newest)", "Date: Newest"),
    DATE_ASC("date_asc", "Date Taken (Oldest)", "Date: Oldest"),
    UPDATED_DESC("updated_desc", "Recently Updated", "Last Updated"),
    RATING_DESC("rating_desc", "Highest Rated", "Top Rated"),
    RANDOM("random", "Random (Shuffle)", "Random"),
    ;

    fun next(): PhotoSortOrder = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromApi(raw: String?): PhotoSortOrder =
            entries.firstOrNull { it.apiValue == raw } ?: DATE_DESC
    }
}

enum class SlideshowTransition(
    val storageKey: String,
    val label: String,
    val shortLabel: String,
) {
    CROSSFADE("crossfade", "Crossfade (Exact Framing)", "Crossfade"),
    KEN_BURNS("kenBurns", "Ken Burns (Fill Screen)", "Ken Burns"),
    CUT("cut", "Cut (Instant)", "Cut"),
    ;

    fun next(): SlideshowTransition = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromKey(raw: String?): SlideshowTransition =
            entries.firstOrNull { it.storageKey == raw } ?: CROSSFADE
    }
}

enum class SlideshowOrder(
    val storageKey: String,
    val label: String,
) {
    NEWEST_FIRST("newestFirst", "Newest First"),
    CHRONOLOGICAL("chronological", "Chronological"),
    SHUFFLE("shuffle", "Shuffle"),
    ;

    fun next(): SlideshowOrder = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromKey(raw: String?): SlideshowOrder =
            entries.firstOrNull { it.storageKey == raw } ?: NEWEST_FIRST
    }
}

enum class SlideshowOverlay(
    val storageKey: String,
    val label: String,
) {
    MINIMAL("minimal", "Minimal"),
    EXIF("exif", "Full EXIF"),
    OFF("off", "Off"),
    ;

    fun next(): SlideshowOverlay = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromKey(raw: String?): SlideshowOverlay =
            entries.firstOrNull { it.storageKey == raw } ?: MINIMAL
    }
}

enum class SlideshowInterval(val seconds: Int) {
    FIVE(5),
    EIGHT(8),
    TWELVE(12),
    TWENTY(20),
    ;

    val label: String get() = "${seconds}s"

    fun next(): SlideshowInterval = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromSeconds(value: Int): SlideshowInterval =
            entries.firstOrNull { it.seconds == value } ?: EIGHT
    }
}

data class ViewerSession(
    val title: String,
    val photos: List<PhotoSummary>,
    val originalPhotos: List<PhotoSummary>,
    val initialIndex: Int,
    val autoStartSlideshow: Boolean,
    val isShuffled: Boolean,
    val filter: PhotoFilter?,
    val nextCursor: String?,
    val id: String = UUID.randomUUID().toString(),
)
