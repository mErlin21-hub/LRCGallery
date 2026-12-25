package com.lrcgallery.tv.ui.screens

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Camera
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import coil.compose.AsyncImage
import coil.request.ImageRequest
import com.lrcgallery.tv.model.FolderItem
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.model.PhotoSummary
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.components.EventCard
import com.lrcgallery.tv.ui.components.PhotoCard
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.delay
import java.text.NumberFormat

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun HomeScreen(
    appState: AppState,
    onSelectEvent: (FolderItem) -> Unit,
    onBrowsePhotos: () -> Unit,
) {
    val heroPool = remember(appState.homeFiveStars, appState.homeFavorites, appState.homeRecent) {
        val base = when {
            appState.homeFiveStars.isNotEmpty() -> appState.homeFiveStars
            appState.homeFavorites.isNotEmpty() -> appState.homeFavorites
            else -> appState.homeRecent
        }
        val landscape = base.filter { it.aspectRatio >= 1.15 }
        if (landscape.size >= 2) landscape else base
    }

    var shuffledHero by remember { mutableStateOf<List<PhotoSummary>>(emptyList()) }
    var heroIndex by remember { mutableIntStateOf(0) }

    LaunchedEffect(heroPool.map { it.id }) {
        shuffledHero = heroPool.shuffled()
        heroIndex = 0
    }

    val isViewerOpen = appState.activeViewer != null
    LaunchedEffect(shuffledHero.size, isViewerOpen) {
        if (isViewerOpen || shuffledHero.size <= 1) return@LaunchedEffect
        while (true) {
            delay(12_000)
            if (heroIndex + 1 >= shuffledHero.size) {
                val lastId = shuffledHero.lastOrNull()?.id
                val next = heroPool.shuffled().toMutableList()
                if (next.size > 1 && next.first().id == lastId) {
                    val alt = next.removeAt(1)
                    next.add(0, alt)
                }
                shuffledHero = next
                heroIndex = 0
            } else {
                heroIndex += 1
            }
        }
    }

    val heroPhoto = shuffledHero.getOrNull(heroIndex) ?: heroPool.firstOrNull()
    val numberFmt = remember { NumberFormat.getIntegerInstance() }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioColors.Bg),
        contentPadding = PaddingValues(bottom = 44.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item(key = "hero") {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(275.dp)
                    .background(StudioColors.Surface),
            ) {
                Crossfade(
                    targetState = heroPhoto,
                    animationSpec = tween(900),
                    label = "heroCrossfade",
                    modifier = Modifier.fillMaxSize(),
                ) { photo ->
                    if (photo != null) {
                        AsyncImage(
                            model = ImageRequest.Builder(LocalContext.current)
                                .data(appState.mediaUrl(photo.viewUrl))
                                .build(),
                            contentDescription = null,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                }

                // Left gradient scrim
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.horizontalGradient(
                                colors = listOf(
                                    StudioColors.Bg.copy(alpha = 0.94f),
                                    StudioColors.Bg.copy(alpha = 0.56f),
                                    Color.Transparent,
                                )
                            )
                        )
                )

                // Bottom gradient scrim
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                colors = listOf(
                                    Color.Transparent,
                                    StudioColors.Bg.copy(alpha = 0.30f),
                                    StudioColors.Bg,
                                )
                            )
                        )
                )

                Column(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .padding(horizontal = 42.dp, vertical = 22.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Camera,
                            contentDescription = null,
                            tint = StudioColors.Amber,
                            modifier = Modifier.size(16.dp),
                        )
                        Text(
                            text = "LRCGALLERY 4K",
                            color = StudioColors.Amber,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 2.sp,
                        )
                    }

                    val headline = if (appState.homeFiveStars.isNotEmpty() || appState.homeFavorites.isNotEmpty()) {
                        "Featured Moments"
                    } else {
                        "Your Lightroom Library"
                    }
                    Text(
                        text = headline,
                        color = Color.White,
                        fontSize = 40.sp,
                        fontWeight = FontWeight.Bold,
                    )

                    Text(
                        text = "${numberFmt.format(appState.totalPhotos)} curated photos · Ready for 4K playback",
                        color = Color.White.copy(alpha = 0.78f),
                        fontSize = 16.sp,
                    )

                    Spacer(modifier = Modifier.height(6.dp))

                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        Button(
                            onClick = {
                                val pool = when {
                                    appState.homeFiveStars.isNotEmpty() -> appState.homeFiveStars
                                    appState.homeFavorites.isNotEmpty() -> appState.homeFavorites
                                    else -> appState.homeRecent
                                }
                                val filter = when {
                                    appState.homeFiveStars.isNotEmpty() -> PhotoFilter(minRating = 5)
                                    appState.homeFavorites.isNotEmpty() -> PhotoFilter(favOnly = true)
                                    else -> PhotoFilter()
                                }
                                appState.openViewer(
                                    title = if (appState.homeFiveStars.isNotEmpty()) "5 Stars" else "Featured",
                                    photos = pool,
                                    startIndex = 0,
                                    autoStartSlideshow = true,
                                    filter = filter,
                                )
                            },
                            enabled = appState.homeRecent.isNotEmpty(),
                            colors = ButtonDefaults.colors(
                                containerColor = StudioColors.Amber,
                                contentColor = Color(0xFF12100C),
                                focusedContainerColor = Color(0xFFFBBF24),
                                focusedContentColor = Color(0xFF12100C),
                            ),
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text(
                                text = if (appState.homeFiveStars.isNotEmpty()) "Play 5★ Slideshow" else "Play Slideshow",
                                fontWeight = FontWeight.Bold,
                            )
                        }

                        OutlinedButton(
                            onClick = {
                                appState.startShuffledSlideshow(
                                    title = "Shuffle All",
                                    filter = PhotoFilter(),
                                    fallbackPhotos = appState.homeRecent,
                                )
                            },
                            enabled = appState.homeRecent.isNotEmpty() && !appState.isStartingShuffle,
                        ) {
                            Icon(Icons.Rounded.Shuffle, null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Shuffle All")
                        }

                        OutlinedButton(onClick = onBrowsePhotos) {
                            Icon(Icons.Rounded.GridView, null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Browse Catalog")
                        }
                    }
                }
            }
        }

        if (appState.folders.isNotEmpty()) {
            item(key = "events_shelf") {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        text = "Recent Events",
                        color = StudioColors.TextPrimary,
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 42.dp),
                    )
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 42.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(appState.folders.take(12), key = { it.id }) { folder ->
                            EventCard(
                                folder = folder,
                                baseUrl = appState.settings.serverUrl,
                                width = 224.dp,
                                onClick = { onSelectEvent(folder) },
                            )
                        }
                    }
                }
            }
        }

        if (appState.homeFavorites.isNotEmpty()) {
            item(key = "favorites_shelf") {
                PhotoShelf(
                    title = "Favorites",
                    photos = appState.homeFavorites,
                    filter = PhotoFilter(favOnly = true),
                    appState = appState,
                )
            }
        }

        if (appState.homeFiveStars.isNotEmpty()) {
            item(key = "five_stars_shelf") {
                PhotoShelf(
                    title = "5 Stars",
                    photos = appState.homeFiveStars,
                    filter = PhotoFilter(minRating = 5),
                    appState = appState,
                )
            }
        }

        if (appState.homeRecent.isNotEmpty()) {
            item(key = "recent_shelf") {
                PhotoShelf(
                    title = "Recently Taken",
                    photos = appState.homeRecent,
                    filter = PhotoFilter(),
                    appState = appState,
                )
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun PhotoShelf(
    title: String,
    photos: List<PhotoSummary>,
    filter: PhotoFilter,
    appState: AppState,
) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 42.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = title,
                color = StudioColors.TextPrimary,
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
            )
            Spacer(modifier = Modifier.weight(1f))
            OutlinedButton(
                onClick = {
                    appState.startShuffledSlideshow(title = title, filter = filter, fallbackPhotos = photos)
                },
                enabled = !appState.isStartingShuffle,
            ) {
                Icon(Icons.Rounded.Shuffle, null, modifier = Modifier.size(16.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text("Shuffle", fontSize = 13.sp)
            }
            OutlinedButton(
                onClick = {
                    appState.openViewer(
                        title = title,
                        photos = photos,
                        startIndex = 0,
                        autoStartSlideshow = true,
                        filter = filter,
                    )
                },
            ) {
                Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(16.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text("Slideshow", fontSize = 13.sp)
            }
        }

        LazyRow(
            contentPadding = PaddingValues(horizontal = 42.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            itemsIndexed(photos, key = { _, p -> p.id }) { index, photo ->
                PhotoCard(
                    photo = photo,
                    baseUrl = appState.settings.serverUrl,
                    isFavorited = appState.isFavorited(photo),
                    width = 230.dp,
                    onClick = {
                        appState.openViewer(
                            title = title,
                            photos = photos,
                            startIndex = index,
                            autoStartSlideshow = false,
                            filter = filter,
                        )
                    },
                )
            }
        }
    }
}
