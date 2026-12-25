package com.lrcgallery.tv.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.lrcgallery.tv.model.PhotoSortOrder
import com.lrcgallery.tv.model.SlideshowInterval
import com.lrcgallery.tv.model.SlideshowOrder
import com.lrcgallery.tv.model.SlideshowOverlay
import com.lrcgallery.tv.model.SlideshowTransition
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

class AppSettings(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private var _serverUrl by mutableStateOf(prefs.getString(KEY_SERVER_URL, "") ?: "")
    var serverUrl: String
        get() = _serverUrl
        set(value) {
            _serverUrl = value
            prefs.edit().putString(KEY_SERVER_URL, value).apply()
        }

    private var _deviceToken by mutableStateOf(prefs.getString(KEY_DEVICE_TOKEN, null))
    var deviceToken: String?
        get() = _deviceToken
        set(value) {
            _deviceToken = value
            if (value == null) {
                prefs.edit().remove(KEY_DEVICE_TOKEN).apply()
            } else {
                prefs.edit().putString(KEY_DEVICE_TOKEN, value).apply()
            }
        }

    private var _photoSort by mutableStateOf(PhotoSortOrder.fromApi(prefs.getString(KEY_PHOTO_SORT, null)))
    var photoSort: PhotoSortOrder
        get() = _photoSort
        set(value) {
            _photoSort = value
            prefs.edit().putString(KEY_PHOTO_SORT, value.apiValue).apply()
        }

    private var _slideshowTransition by mutableStateOf(
        SlideshowTransition.fromKey(prefs.getString(KEY_TRANSITION, null))
    )
    var slideshowTransition: SlideshowTransition
        get() = _slideshowTransition
        set(value) {
            _slideshowTransition = value
            prefs.edit().putString(KEY_TRANSITION, value.storageKey).apply()
        }

    private var _slideshowInterval by mutableStateOf(
        SlideshowInterval.fromSeconds(prefs.getInt(KEY_INTERVAL, SlideshowInterval.EIGHT.seconds))
    )
    var slideshowInterval: SlideshowInterval
        get() = _slideshowInterval
        set(value) {
            _slideshowInterval = value
            prefs.edit().putInt(KEY_INTERVAL, value.seconds).apply()
        }

    private var _slideshowOrder by mutableStateOf(
        SlideshowOrder.fromKey(prefs.getString(KEY_ORDER, null))
    )
    var slideshowOrder: SlideshowOrder
        get() = _slideshowOrder
        set(value) {
            _slideshowOrder = value
            prefs.edit().putString(KEY_ORDER, value.storageKey).apply()
        }

    private var _slideshowOverlay by mutableStateOf(
        SlideshowOverlay.fromKey(prefs.getString(KEY_OVERLAY, null))
    )
    var slideshowOverlay: SlideshowOverlay
        get() = _slideshowOverlay
        set(value) {
            _slideshowOverlay = value
            prefs.edit().putString(KEY_OVERLAY, value.storageKey).apply()
        }

    companion object {
        private const val PREFS_NAME = "lrcgallery_tv_prefs"
        private const val KEY_SERVER_URL = "server_url"
        private const val KEY_DEVICE_TOKEN = "device_token"
        private const val KEY_PHOTO_SORT = "photo_sort"
        private const val KEY_TRANSITION = "slideshow_transition"
        private const val KEY_INTERVAL = "slideshow_interval"
        private const val KEY_ORDER = "slideshow_order"
        private const val KEY_OVERLAY = "slideshow_overlay"

        fun normalizeUrl(raw: String): String? {
            var trimmed = raw.trim()
            if (trimmed.isEmpty()) return null
            if (!trimmed.startsWith("http://", ignoreCase = true) &&
                !trimmed.startsWith("https://", ignoreCase = true)
            ) {
                trimmed = "http://$trimmed"
            }
            val parsed = trimmed.toHttpUrlOrNull() ?: return null
            if (parsed.host.isBlank()) return null
            return parsed.toString().trimEnd('/')
        }

        fun resolveMediaUrl(baseUrl: String, path: String): String {
            if (path.startsWith("http://", ignoreCase = true) ||
                path.startsWith("https://", ignoreCase = true)
            ) {
                return path
            }
            val base = baseUrl.trimEnd('/')
            val rel = if (path.startsWith("/")) path else "/$path"
            return "$base$rel"
        }
    }
}
