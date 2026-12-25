package com.lrcgallery.tv.ui.screens

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.drawable.BitmapDrawable
import android.view.KeyEvent
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.graphics.drawable.toBitmap
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import coil.imageLoader
import coil.request.CachePolicy
import coil.request.ImageRequest
import coil.request.SuccessResult
import coil.size.Precision
import coil.size.Scale
import coil.size.Size
import com.lrcgallery.tv.model.PhotoDetail
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.model.SlideshowOverlay
import com.lrcgallery.tv.model.SlideshowTransition
import com.lrcgallery.tv.model.ViewerSession
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.components.Photo4KSurfaceView
import com.lrcgallery.tv.ui.components.detectPhysicalDisplaySize
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun FullScreenViewerOverlay(
    session: ViewerSession,
    appState: AppState,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val settings = appState.settings
    val (surfaceW, surfaceH) = remember(context) { detectPhysicalDisplaySize(context) }

    var surfaceViewRef by remember { mutableStateOf<Photo4KSurfaceView?>(null) }
    var currentBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var previousBitmap by remember { mutableStateOf<Bitmap?>(null) }

    // Keep TV screen awake during full-screen viewing / slideshow and release 4K bitmaps on exit
    DisposableEffect(Unit) {
        val window = (context as? Activity)?.window
        window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose {
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            surfaceViewRef?.clearReferences()
            currentBitmap = null
            previousBitmap = null
        }
    }

    BackHandler { onClose() }

    var photos by remember(session.id) { mutableStateOf(session.photos) }
    var nextCursor by remember(session.id) { mutableStateOf(session.nextCursor) }
    var isShuffled by remember(session.id) { mutableStateOf(session.isShuffled) }
    var currentIndex by remember(session.id) {
        mutableIntStateOf(session.initialIndex.coerceIn(0, (session.photos.size - 1).coerceAtLeast(0)))
    }
    var isPlaying by remember(session.id) { mutableStateOf(session.autoStartSlideshow) }
    var showHud by remember(session.id) { mutableStateOf(!session.autoStartSlideshow) }
    var hudBump by remember { mutableIntStateOf(0) }
    var detail by remember { mutableStateOf<PhotoDetail?>(null) }
    var isFetchingMore by remember { mutableStateOf(false) }

    val rootFocus = remember { FocusRequester() }
    val playBtnFocus = remember { FocusRequester() }

    val currentPhoto = photos.getOrNull(currentIndex) ?: return
    val isFavorited = appState.isFavorited(currentPhoto)
    val transition = settings.slideshowTransition
    val overlay = settings.slideshowOverlay
    val intervalSec = settings.slideshowInterval.seconds

    fun bumpHud(show: Boolean = true) {
        showHud = show
        hudBump += 1
    }

    fun stepPhoto(delta: Int) {
        if (photos.isEmpty()) return
        val next = currentIndex + delta
        when {
            next in photos.indices -> currentIndex = next
            next >= photos.size -> {
                if (isShuffled) {
                    val filter = session.filter ?: PhotoFilter()
                    scope.launch {
                        val fresh = appState.fetchRandomBatch(filter, limit = 300)
                        if (fresh.isNotEmpty()) {
                            photos = fresh
                            currentIndex = 0
                        } else {
                            photos = photos.shuffled()
                            currentIndex = 0
                        }
                    }
                } else {
                    currentIndex = 0
                }
            }
            next < 0 -> currentIndex = photos.lastIndex
        }
    }

    // Fetch next page or fresh random batch before reaching the end
    LaunchedEffect(currentIndex, photos.size, isShuffled, nextCursor) {
        if (isFetchingMore) return@LaunchedEffect
        val remaining = photos.size - 1 - currentIndex
        if (isShuffled && remaining <= 12) {
            isFetchingMore = true
            try {
                val fresh = appState.fetchRandomBatch(session.filter ?: PhotoFilter(), limit = 200)
                if (fresh.isNotEmpty()) {
                    val existing = photos.asSequence().map { it.id }.toHashSet()
                    val added = fresh.filter { it.id !in existing }
                    if (added.isNotEmpty()) {
                        photos = photos + added
                    }
                }
            } finally {
                isFetchingMore = false
            }
        } else if (!isShuffled && remaining <= 15 && nextCursor != null && session.filter != null) {
            isFetchingMore = true
            try {
                val page = appState.api.listPhotos(
                    baseUrl = appState.settings.serverUrl,
                    token = appState.settings.deviceToken,
                    filter = session.filter,
                    cursor = nextCursor,
                    limit = 100,
                    sort = appState.settings.photoSort.apiValue,
                )
                val existing = photos.asSequence().map { it.id }.toHashSet()
                val added = page.items.filter { it.pickFlag != -1 && it.id !in existing }
                photos = photos + added
                nextCursor = page.nextCursor
            } catch (_: Exception) {
            } finally {
                isFetchingMore = false
            }
        }
    }

    // Fetch EXIF / detail metadata for the active photo
    LaunchedEffect(currentPhoto.id) {
        detail = runCatching {
            appState.api.getPhoto(
                baseUrl = appState.settings.serverUrl,
                token = appState.settings.deviceToken,
                id = currentPhoto.id,
            )
        }.getOrNull()
    }

    val imageUrl = appState.mediaUrl(currentPhoto.fullUrl ?: currentPhoto.viewUrl)

    // Decode full-resolution photo and render onto the native 4K SurfaceView
    LaunchedEffect(currentPhoto.id, transition, surfaceViewRef) {
        val sv = surfaceViewRef ?: return@LaunchedEffect
        val loader = context.imageLoader
        val cropFill = transition == SlideshowTransition.KEN_BURNS

        val loadedBitmap = withContext(Dispatchers.IO) {
            val req = ImageRequest.Builder(context)
                .data(imageUrl)
                .size(Size(surfaceW, surfaceH))
                .scale(if (cropFill) Scale.FILL else Scale.FIT)
                .precision(Precision.INEXACT)
                .bitmapConfig(Bitmap.Config.ARGB_8888)
                .allowHardware(false)
                .memoryCachePolicy(CachePolicy.DISABLED)
                .diskCachePolicy(CachePolicy.ENABLED)
                .build()
            val result = loader.execute(req)
            if (result is SuccessResult) {
                val drawable = result.drawable
                if (drawable is BitmapDrawable) drawable.bitmap else drawable.toBitmap()
            } else {
                null
            }
        }

        if (!isActive || loadedBitmap == null) return@LaunchedEffect

        val prev = currentBitmap
        previousBitmap = prev
        currentBitmap = loadedBitmap

        when (transition) {
            SlideshowTransition.CUT -> {
                sv.renderFrame(
                    current = loadedBitmap,
                    previous = null,
                    crossfadeAlpha = 1f,
                    cropFill = false,
                    zoom = 1f,
                    panOffsetPx = 0f,
                )
                previousBitmap = null
            }
            SlideshowTransition.CROSSFADE -> {
                if (prev != null && !prev.isRecycled) {
                    val startNs = withFrameNanos { it }
                    val durationNs = 550_000_000L
                    while (isActive) {
                        val elapsed = withFrameNanos { it } - startNs
                        val t = (elapsed.toFloat() / durationNs.toFloat()).coerceIn(0f, 1f)
                        sv.renderFrame(
                            current = loadedBitmap,
                            previous = prev,
                            crossfadeAlpha = t,
                            cropFill = false,
                            zoom = 1f,
                            panOffsetPx = 0f,
                        )
                        if (t >= 1f) break
                    }
                } else {
                    sv.renderFrame(
                        current = loadedBitmap,
                        previous = null,
                        crossfadeAlpha = 1f,
                        cropFill = false,
                        zoom = 1f,
                        panOffsetPx = 0f,
                    )
                }
                previousBitmap = null
            }
            SlideshowTransition.KEN_BURNS -> {
                val fadeDurationNs = 550_000_000L
                val totalDurationNs = (intervalSec.coerceAtLeast(3) * 1_000_000_000L)
                val dir = if (currentIndex % 2 == 0) 1f else -1f
                val maxPanPx = surfaceW * 0.025f
                val startNs = withFrameNanos { it }
                var clearedPrev = prev == null || prev.isRecycled
                while (isActive) {
                    val elapsed = withFrameNanos { it } - startNs
                    val fadeT = if (clearedPrev) 1f else (elapsed.toFloat() / fadeDurationNs.toFloat()).coerceIn(0f, 1f)
                    val kbT = (elapsed.toFloat() / totalDurationNs.toFloat()).coerceIn(0f, 1f)
                    val zoom = 1.0f + 0.07f * kbT
                    val pan = dir * (kbT - 0.5f) * 2f * maxPanPx
                    sv.renderFrame(
                        current = loadedBitmap,
                        previous = if (clearedPrev) null else prev,
                        crossfadeAlpha = fadeT,
                        cropFill = true,
                        zoom = zoom,
                        panOffsetPx = pan,
                    )
                    if (!clearedPrev && fadeT >= 1f) {
                        previousBitmap = null
                        clearedPrev = true
                    }
                    if (kbT >= 1f) break
                }
            }
        }

        // Prefetch next single photo into disk cache only after transition completes
        val nextIdx = (currentIndex + 1) % photos.size
        val nextPhoto = photos.getOrNull(nextIdx)
        if (nextPhoto != null && nextPhoto.id != currentPhoto.id) {
            val nextUrl = appState.mediaUrl(nextPhoto.fullUrl ?: nextPhoto.viewUrl)
            loader.enqueue(
                ImageRequest.Builder(context)
                    .data(nextUrl)
                    .size(Size(surfaceW, surfaceH))
                    .memoryCachePolicy(CachePolicy.DISABLED)
                    .diskCachePolicy(CachePolicy.ENABLED)
                    .build()
            )
        }
    }

    // Auto-advance slideshow timer
    LaunchedEffect(isPlaying, intervalSec, currentPhoto.id) {
        if (!isPlaying) return@LaunchedEffect
        delay(intervalSec * 1000L)
        stepPhoto(1)
    }

    // Auto-hide HUD while playing
    LaunchedEffect(showHud, isPlaying, hudBump) {
        if (showHud && isPlaying) {
            delay(5000)
            showHud = false
        }
    }

    // Move focus to play button when HUD appears, or root when hidden
    LaunchedEffect(showHud) {
        runCatching {
            if (showHud) playBtnFocus.requestFocus() else rootFocus.requestFocus()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .focusRequester(rootFocus)
            .focusable()
            .onPreviewKeyEvent { keyEvent ->
                val native = keyEvent.nativeKeyEvent
                if (native.action != KeyEvent.ACTION_DOWN) return@onPreviewKeyEvent false
                when (native.keyCode) {
                    KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> {
                        isPlaying = !isPlaying
                        bumpHud(true)
                        true
                    }
                    KeyEvent.KEYCODE_DPAD_LEFT -> {
                        if (!showHud) {
                            stepPhoto(-1)
                            true
                        } else {
                            bumpHud(true)
                            false
                        }
                    }
                    KeyEvent.KEYCODE_DPAD_RIGHT -> {
                        if (!showHud) {
                            stepPhoto(1)
                            true
                        } else {
                            bumpHud(true)
                            false
                        }
                    }
                    KeyEvent.KEYCODE_DPAD_CENTER,
                    KeyEvent.KEYCODE_ENTER,
                    KeyEvent.KEYCODE_DPAD_UP,
                    KeyEvent.KEYCODE_DPAD_DOWN, -> {
                        if (!showHud) {
                            bumpHud(true)
                            true
                        } else {
                            hudBump += 1
                            false
                        }
                    }
                    else -> false
                }
            },
    ) {
        AndroidView(
            factory = { ctx ->
                Photo4KSurfaceView(ctx, surfaceW, surfaceH).also { sv ->
                    surfaceViewRef = sv
                }
            },
            modifier = Modifier.fillMaxSize(),
        )

        // Info Overlay (bottom-left)
        if (overlay != SlideshowOverlay.OFF) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.72f))
                        )
                    )
                    .padding(
                        start = 42.dp,
                        end = 42.dp,
                        top = 48.dp,
                        bottom = if (showHud) 92.dp else 30.dp,
                    ),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    val heading = detail?.folderName ?: session.title
                    Text(
                        text = heading,
                        color = Color.White,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    val metaParts = mutableListOf<String>()
                    detail?.formattedDate()?.takeIf { it.isNotEmpty() }?.let { metaParts.add(it) }
                    detail?.locationSummary()?.let { metaParts.add(it) }
                    if (metaParts.isNotEmpty()) {
                        Text(
                            text = metaParts.joinToString("  ·  "),
                            color = Color.White.copy(alpha = 0.78f),
                            fontSize = 13.sp,
                        )
                    }
                    if (overlay == SlideshowOverlay.EXIF) {
                        detail?.exifSummary()?.let { exif ->
                            Text(
                                text = exif,
                                color = Color.White.copy(alpha = 0.65f),
                                fontSize = 12.sp,
                            )
                        }
                    }
                }
            }
        }

        // Interactive HUD bar
        AnimatedVisibility(
            visible = showHud,
            enter = fadeIn(tween(200)),
            exit = fadeOut(tween(250)),
            modifier = Modifier.align(Alignment.BottomCenter),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 36.dp, vertical = 24.dp)
                    .background(Color(0xD9141419), RoundedCornerShape(14.dp))
                    .padding(horizontal = 18.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(onClick = onClose) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, "Back", modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Back", fontSize = 13.sp)
                }

                Button(
                    onClick = {
                        isPlaying = !isPlaying
                        bumpHud(true)
                    },
                    modifier = Modifier.focusRequester(playBtnFocus),
                    colors = ButtonDefaults.colors(
                        containerColor = StudioColors.Amber,
                        contentColor = Color(0xFF12100C),
                        focusedContainerColor = Color(0xFFFBBF24),
                        focusedContentColor = Color(0xFF12100C),
                    ),
                ) {
                    Icon(
                        imageVector = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (isPlaying) "Pause" else "Play", fontWeight = FontWeight.Bold, fontSize = 13.sp)
                }

                OutlinedButton(
                    onClick = {
                        bumpHud(true)
                        if (!isShuffled) {
                            isShuffled = true
                            scope.launch {
                                val fresh = appState.fetchRandomBatch(session.filter ?: PhotoFilter(), limit = 300)
                                if (fresh.isNotEmpty()) {
                                    photos = fresh
                                    currentIndex = 0
                                } else {
                                    photos = photos.shuffled()
                                    currentIndex = 0
                                }
                            }
                        } else {
                            isShuffled = false
                            photos = session.originalPhotos.ifEmpty { photos }
                            currentIndex = 0
                        }
                    },
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Shuffle,
                        contentDescription = null,
                        tint = if (isShuffled) StudioColors.Amber else Color.White,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (isShuffled) "Shuffle: On" else "Shuffle", fontSize = 13.sp)
                }

                OutlinedButton(
                    onClick = {
                        bumpHud(true)
                        scope.launch { appState.toggleFavorite(currentPhoto.id) }
                    },
                ) {
                    Icon(
                        imageVector = if (isFavorited) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        contentDescription = null,
                        tint = if (isFavorited) StudioColors.Rose else Color.White,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (isFavorited) "Favorited" else "Favorite", fontSize = 13.sp)
                }

                OutlinedButton(
                    onClick = {
                        bumpHud(true)
                        settings.slideshowTransition = transition.next()
                    },
                ) {
                    Icon(Icons.Rounded.AutoFixHigh, null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(transition.shortLabel, fontSize = 13.sp)
                }

                OutlinedButton(
                    onClick = {
                        bumpHud(true)
                        settings.slideshowOverlay = overlay.next()
                    },
                ) {
                    Icon(Icons.Rounded.Info, null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(overlay.label, fontSize = 13.sp)
                }

                Spacer(modifier = Modifier.weight(1f))

                Text(
                    text = "${currentIndex + 1} / ${photos.size}",
                    color = StudioColors.TextSecondary,
                    fontSize = 13.sp,
                )
            }
        }
    }
}
