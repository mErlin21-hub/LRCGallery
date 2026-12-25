package com.lrcgallery.tv.state

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.lrcgallery.tv.data.ApiClient
import com.lrcgallery.tv.data.AppSettings
import com.lrcgallery.tv.model.AuthUser
import com.lrcgallery.tv.model.CollectionItem
import com.lrcgallery.tv.model.DeviceCodeResponse
import com.lrcgallery.tv.model.FolderItem
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.model.PhotoSummary
import com.lrcgallery.tv.model.SlideshowOrder
import com.lrcgallery.tv.model.ViewerSession
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

sealed interface ConnectionState {
    data object Setup : ConnectionState
    data object Connecting : ConnectionState
    data class Pairing(val code: DeviceCodeResponse) : ConnectionState
    data object Connected : ConnectionState
    data class Error(val message: String) : ConnectionState
}

class AppState(
    val settings: AppSettings,
    val api: ApiClient,
    private val scope: CoroutineScope,
) {
    var connectionState by mutableStateOf<ConnectionState>(ConnectionState.Setup)
        private set

    var totalPhotos by mutableIntStateOf(0)
        private set
    var serverVersion by mutableStateOf("")
        private set
    var authEnforced by mutableStateOf(false)
        private set
    var currentUser by mutableStateOf<AuthUser?>(null)
        private set

    var folders by mutableStateOf<List<FolderItem>>(emptyList())
        private set
    var collections by mutableStateOf<List<CollectionItem>>(emptyList())
        private set

    var homeRecent by mutableStateOf<List<PhotoSummary>>(emptyList())
        private set
    var homeFavorites by mutableStateOf<List<PhotoSummary>>(emptyList())
        private set
    var homeFiveStars by mutableStateOf<List<PhotoSummary>>(emptyList())
        private set

    var isLoadingCatalog by mutableStateOf(false)
        private set
    var isStartingShuffle by mutableStateOf(false)
        private set

    var activeViewer by mutableStateOf<ViewerSession?>(null)

    val favoriteOverrides = mutableStateMapOf<Int, Int>()

    private var pairingJob: Job? = null

    fun bootstrapIfConfigured(intentServerUrl: String?) {
        val candidate = intentServerUrl?.trim().takeUnless { it.isNullOrEmpty() }
            ?: settings.serverUrl.trim().takeUnless { it.isEmpty() }
        if (candidate != null) {
            scope.launch { connect(candidate) }
        } else {
            connectionState = ConnectionState.Setup
        }
    }

    suspend fun connect(rawUrl: String) {
        pairingJob?.cancel()
        pairingJob = null

        val baseUrl = AppSettings.normalizeUrl(rawUrl)
        if (baseUrl == null) {
            connectionState = ConnectionState.Error(
                "Please enter a valid server URL, such as http://192.168.1.10:8090"
            )
            return
        }

        settings.serverUrl = baseUrl
        connectionState = ConnectionState.Connecting

        try {
            val health = api.health(baseUrl)
            totalPhotos = health.totalPhotos
            serverVersion = health.version

            val status = api.authStatus(baseUrl, settings.deviceToken)
            authEnforced = status.authEnforced
            currentUser = status.user

            if (status.authEnforced && status.user == null) {
                settings.deviceToken = null
                startDevicePairing(baseUrl)
            } else {
                connectionState = ConnectionState.Connected
                loadCatalog()
            }
        } catch (e: Exception) {
            connectionState = ConnectionState.Error(e.message ?: "Unable to connect to server")
        }
    }

    fun restartPairing() {
        val baseUrl = settings.serverUrl.takeIf { it.isNotBlank() } ?: run {
            connectionState = ConnectionState.Setup
            return
        }
        pairingJob?.cancel()
        pairingJob = null
        scope.launch {
            connectionState = ConnectionState.Connecting
            try {
                startDevicePairing(baseUrl)
            } catch (e: Exception) {
                connectionState = ConnectionState.Error(e.message ?: "Failed to start pairing")
            }
        }
    }

    fun cancelPairing() {
        pairingJob?.cancel()
        pairingJob = null
        connectionState = ConnectionState.Setup
    }

    private suspend fun startDevicePairing(baseUrl: String) {
        val code = api.requestDeviceCode(baseUrl, "Google TV")
        connectionState = ConnectionState.Pairing(code)

        pairingJob = scope.launch {
            while (isActive) {
                delay(2000)
                try {
                    val poll = api.pollDeviceCode(baseUrl, code.deviceCode)
                    when (poll.status) {
                        "approved" -> {
                            val token = poll.token
                            if (!token.isNullOrBlank()) {
                                settings.deviceToken = token
                                val status = runCatching { api.authStatus(baseUrl, token) }.getOrNull()
                                currentUser = status?.user
                                connectionState = ConnectionState.Connected
                                loadCatalog()
                                return@launch
                            }
                        }
                        "expired" -> {
                            connectionState = ConnectionState.Error(
                                "Pairing code expired. Request a new code to try again."
                            )
                            return@launch
                        }
                    }
                } catch (_: Exception) {
                    // Keep polling silently on transient LAN hiccups
                }
            }
        }
    }

    suspend fun loadCatalog() {
        val baseUrl = settings.serverUrl.takeIf { it.isNotBlank() } ?: return
        val token = settings.deviceToken
        isLoadingCatalog = true
        try {
            coroutineScope {
                val healthDeferred = async { runCatching { api.health(baseUrl) }.getOrNull() }
                val foldersDeferred = async { runCatching { api.listFolders(baseUrl, token) }.getOrNull() }
                val collectionsDeferred = async { runCatching { api.listCollections(baseUrl, token) }.getOrNull() }
                val recentDeferred = async {
                    runCatching {
                        api.listPhotos(baseUrl, token, filter = PhotoFilter(), limit = 36, sort = "date_desc")
                    }.getOrNull()
                }
                val favDeferred = async {
                    runCatching {
                        api.listPhotos(baseUrl, token, filter = PhotoFilter(favOnly = true), limit = 36, sort = "date_desc")
                    }.getOrNull()
                }
                val fiveDeferred = async {
                    runCatching {
                        api.listPhotos(baseUrl, token, filter = PhotoFilter(minRating = 5), limit = 36, sort = "date_desc")
                    }.getOrNull()
                }

                healthDeferred.await()?.let {
                    totalPhotos = it.totalPhotos
                    serverVersion = it.version
                }
                foldersDeferred.await()?.let { list ->
                    folders = list.filter { it.photoCount > 0 }
                }
                collectionsDeferred.await()?.let { list ->
                    collections = list.filter { it.photoCount > 0 }
                }
                recentDeferred.await()?.let { page ->
                    homeRecent = page.items.filter { it.pickFlag != -1 }
                }
                favDeferred.await()?.let { page ->
                    homeFavorites = page.items.filter { it.pickFlag != -1 }
                }
                fiveDeferred.await()?.let { page ->
                    homeFiveStars = page.items.filter { it.pickFlag != -1 }
                }
            }
        } finally {
            isLoadingCatalog = false
        }
    }

    fun disconnect() {
        pairingJob?.cancel()
        pairingJob = null
        settings.deviceToken = null
        currentUser = null
        folders = emptyList()
        collections = emptyList()
        homeRecent = emptyList()
        homeFavorites = emptyList()
        homeFiveStars = emptyList()
        favoriteOverrides.clear()
        activeViewer = null
        connectionState = ConnectionState.Setup
    }

    fun mediaUrl(path: String): String = AppSettings.resolveMediaUrl(settings.serverUrl, path)

    fun favCount(photo: PhotoSummary): Int = favoriteOverrides[photo.id] ?: photo.familyFavCount

    fun isFavorited(photo: PhotoSummary): Boolean = favCount(photo) > 0

    suspend fun toggleFavorite(photoId: Int): Int? {
        val baseUrl = settings.serverUrl.takeIf { it.isNotBlank() } ?: return null
        return runCatching {
            val res = api.toggleFavorite(baseUrl, settings.deviceToken, photoId)
            favoriteOverrides[photoId] = res.familyFavCount
            res.familyFavCount
        }.getOrNull()
    }

    suspend fun fetchRandomBatch(filter: PhotoFilter, limit: Int = 300): List<PhotoSummary> {
        val baseUrl = settings.serverUrl.takeIf { it.isNotBlank() } ?: return emptyList()
        return runCatching {
            api.listPhotos(
                baseUrl = baseUrl,
                token = settings.deviceToken,
                filter = filter,
                cursor = null,
                limit = limit,
                sort = "random",
            ).items.filter { it.pickFlag != -1 }
        }.getOrDefault(emptyList())
    }

    fun startShuffledSlideshow(
        title: String,
        filter: PhotoFilter,
        fallbackPhotos: List<PhotoSummary> = emptyList(),
    ) {
        if (isStartingShuffle) return
        scope.launch {
            isStartingShuffle = true
            try {
                val fallbackVisible = fallbackPhotos.filter { it.pickFlag != -1 }
                val fetched = fetchRandomBatch(filter, limit = 300)
                val shuffled = fetched.ifEmpty { fallbackVisible.shuffled() }
                if (shuffled.isNotEmpty()) {
                    activeViewer = ViewerSession(
                        title = title,
                        photos = shuffled,
                        originalPhotos = fallbackVisible,
                        initialIndex = 0,
                        autoStartSlideshow = true,
                        isShuffled = true,
                        filter = filter,
                        nextCursor = null,
                    )
                }
            } finally {
                isStartingShuffle = false
            }
        }
    }

    fun openViewer(
        title: String,
        photos: List<PhotoSummary>,
        startIndex: Int = 0,
        autoStartSlideshow: Boolean = false,
        filter: PhotoFilter? = null,
        nextCursor: String? = null,
    ) {
        val visible = photos.filter { it.pickFlag != -1 }
        if (visible.isEmpty()) return

        if (autoStartSlideshow && settings.slideshowOrder == SlideshowOrder.SHUFFLE && filter != null) {
            startShuffledSlideshow(title, filter, visible)
            return
        }

        val ordered: List<PhotoSummary>
        val targetIndex: Int
        val shuffledNow: Boolean

        if (autoStartSlideshow) {
            when (settings.slideshowOrder) {
                SlideshowOrder.NEWEST_FIRST -> {
                    ordered = visible
                    targetIndex = startIndex.coerceIn(0, visible.lastIndex)
                    shuffledNow = false
                }
                SlideshowOrder.CHRONOLOGICAL -> {
                    ordered = visible.reversed()
                    targetIndex = 0
                    shuffledNow = false
                }
                SlideshowOrder.SHUFFLE -> {
                    ordered = visible.shuffled()
                    targetIndex = 0
                    shuffledNow = true
                }
            }
        } else {
            ordered = visible
            targetIndex = startIndex.coerceIn(0, visible.lastIndex)
            shuffledNow = false
        }

        activeViewer = ViewerSession(
            title = title,
            photos = ordered,
            originalPhotos = visible,
            initialIndex = targetIndex,
            autoStartSlideshow = autoStartSlideshow,
            isShuffled = shuffledNow,
            filter = filter,
            nextCursor = if (autoStartSlideshow && settings.slideshowOrder != SlideshowOrder.NEWEST_FIRST) {
                null
            } else {
                nextCursor
            },
        )
    }

    fun closeViewer() {
        activeViewer = null
    }
}
