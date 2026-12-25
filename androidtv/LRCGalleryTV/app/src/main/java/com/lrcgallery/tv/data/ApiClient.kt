package com.lrcgallery.tv.data

import android.content.Context
import coil.ImageLoader
import coil.disk.DiskCache
import coil.memory.MemoryCache
import com.lrcgallery.tv.model.AuthStatusResponse
import com.lrcgallery.tv.model.CollectionItem
import com.lrcgallery.tv.model.CurationFavoriteRequest
import com.lrcgallery.tv.model.CurationUpdateResponse
import com.lrcgallery.tv.model.DeviceCodeRequest
import com.lrcgallery.tv.model.DeviceCodeResponse
import com.lrcgallery.tv.model.DevicePollRequest
import com.lrcgallery.tv.model.DevicePollResponse
import com.lrcgallery.tv.model.FolderItem
import com.lrcgallery.tv.model.HealthResponse
import com.lrcgallery.tv.model.PhotoDetail
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.model.PhotoPageResponse
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.CacheControl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

class ApiException(message: String, val statusCode: Int = 0) : IOException(message)

class ApiClient {
    private val json = Json {
        ignoreUnknownKeys = true
        coerceInputValues = true
    }

    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()

    private val client = OkHttpClient.Builder()
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(25, TimeUnit.SECONDS)
        .writeTimeout(15, TimeUnit.SECONDS)
        .build()

    fun buildImageLoader(context: Context, tokenProvider: () -> String?): ImageLoader {
        val imageClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(45, TimeUnit.SECONDS)
            .addInterceptor { chain ->
                val token = tokenProvider()
                val req = if (!token.isNullOrBlank()) {
                    chain.request().newBuilder()
                        .header("Authorization", "Bearer $token")
                        .build()
                } else {
                    chain.request()
                }
                chain.proceed(req)
            }
            .build()

        return ImageLoader.Builder(context)
            .okHttpClient(imageClient)
            .allowRgb565(false)
            .memoryCache {
                MemoryCache.Builder(context)
                    .maxSizePercent(0.15)
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(context.cacheDir.resolve("coil_images"))
                    .maxSizeBytes(150L * 1024L * 1024L)
                    .build()
            }
            .crossfade(false)
            .build()
    }

    private suspend inline fun <reified T> request(
        baseUrl: String,
        path: String,
        method: String = "GET",
        queryParams: List<Pair<String, String>> = emptyList(),
        bodyJson: String? = null,
        token: String? = null,
    ): T = withContext(Dispatchers.IO) {
        val parsed = "${baseUrl.trimEnd('/')}/${path.trimStart('/')}".toHttpUrlOrNull()
            ?: throw ApiException("Invalid server URL. Example: http://192.168.1.10:8090")

        val urlBuilder = parsed.newBuilder()
        for ((k, v) in queryParams) {
            urlBuilder.addQueryParameter(k, v)
        }

        val reqBuilder = Request.Builder()
            .url(urlBuilder.build())
            .cacheControl(CacheControl.FORCE_NETWORK)

        if (!token.isNullOrBlank()) {
            reqBuilder.header("Authorization", "Bearer $token")
        }

        when (method) {
            "POST" -> reqBuilder.post((bodyJson ?: "{}").toRequestBody(jsonMediaType))
            "PATCH" -> reqBuilder.patch((bodyJson ?: "{}").toRequestBody(jsonMediaType))
            else -> reqBuilder.get()
        }

        client.newCall(reqBuilder.build()).execute().use { response ->
            val raw = response.body?.string().orEmpty()
            if (!response.isSuccessful) {
                val msg = raw.trim().ifEmpty { "Server returned HTTP ${response.code}" }
                throw ApiException("HTTP ${response.code}: $msg", response.code)
            }
            try {
                json.decodeFromString<T>(raw)
            } catch (e: Exception) {
                throw ApiException("Unexpected server response: ${e.message}", response.code)
            }
        }
    }

    suspend fun health(baseUrl: String): HealthResponse =
        request(baseUrl, "api/v1/health")

    suspend fun authStatus(baseUrl: String, token: String?): AuthStatusResponse =
        request(baseUrl, "api/v1/auth/status", token = token)

    suspend fun requestDeviceCode(baseUrl: String, deviceName: String): DeviceCodeResponse =
        request(
            baseUrl = baseUrl,
            path = "api/v1/auth/device/code",
            method = "POST",
            bodyJson = json.encodeToString(DeviceCodeRequest(deviceName)),
        )

    suspend fun pollDeviceCode(baseUrl: String, deviceCode: String): DevicePollResponse =
        request(
            baseUrl = baseUrl,
            path = "api/v1/auth/device/poll",
            method = "POST",
            bodyJson = json.encodeToString(DevicePollRequest(deviceCode)),
        )

    suspend fun listFolders(baseUrl: String, token: String?): List<FolderItem> =
        request(baseUrl, "api/v1/folders", token = token)

    suspend fun listCollections(baseUrl: String, token: String?): List<CollectionItem> =
        request(baseUrl, "api/v1/collections", token = token)

    suspend fun listPhotos(
        baseUrl: String,
        token: String?,
        filter: PhotoFilter = PhotoFilter(),
        cursor: String? = null,
        limit: Int = 100,
        sort: String? = null,
    ): PhotoPageResponse {
        val params = mutableListOf("limit" to limit.toString())
        if (!sort.isNullOrBlank()) params.add("sort" to sort)
        if (!cursor.isNullOrBlank()) params.add("cursor" to cursor)
        filter.folderId?.let { params.add("folder_id" to it.toString()) }
        filter.collectionId?.let { params.add("collection_id" to it.toString()) }
        filter.year?.let { params.add("year" to it.toString()) }
        filter.minRating?.let { params.add("min_rating" to it.toString()) }
        filter.pickFlag?.let { params.add("pick_flag" to it.toString()) }
        if (filter.favOnly == true) params.add("fav_only" to "true")
        filter.query?.trim()?.takeIf { it.isNotEmpty() }?.let { params.add("q" to it) }

        return request(
            baseUrl = baseUrl,
            path = "api/v1/photos",
            queryParams = params,
            token = token,
        )
    }

    suspend fun getPhoto(baseUrl: String, token: String?, id: Int): PhotoDetail =
        request(baseUrl, "api/v1/photos/$id", token = token)

    suspend fun toggleFavorite(baseUrl: String, token: String?, id: Int): CurationUpdateResponse =
        request(
            baseUrl = baseUrl,
            path = "api/v1/photos/$id/curation",
            method = "PATCH",
            bodyJson = json.encodeToString(CurationFavoriteRequest(toggleFavorite = true)),
            token = token,
        )
}
