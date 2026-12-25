package com.lrcgallery.tv.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SwapVert
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.model.PhotoSummary
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.components.PhotoCard
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.launch

enum class PhotoQuickFilter(val label: String, val filter: PhotoFilter) {
    ALL("All", PhotoFilter()),
    FAVORITES("Favorites", PhotoFilter(favOnly = true)),
    FIVE_STARS("5 Stars", PhotoFilter(minRating = 5)),
    FOUR_PLUS("4+ Stars", PhotoFilter(minRating = 4)),
    PICKED("Picked", PhotoFilter(pickFlag = 1)),
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PhotosScreen(appState: AppState) {
    var selected by remember { mutableStateOf(PhotoQuickFilter.ALL) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioColors.Bg),
    ) {
        LazyRow(
            contentPadding = PaddingValues(horizontal = 42.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(PhotoQuickFilter.entries, key = { it.name }) { chip ->
                if (selected == chip) {
                    Button(
                        onClick = { selected = chip },
                        colors = ButtonDefaults.colors(
                            containerColor = StudioColors.Amber,
                            contentColor = Color(0xFF12100C),
                            focusedContainerColor = Color(0xFFFBBF24),
                            focusedContentColor = Color(0xFF12100C),
                        ),
                    ) {
                        Text(chip.label, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                    }
                } else {
                    OutlinedButton(onClick = { selected = chip }) {
                        Text(chip.label, fontSize = 13.sp)
                    }
                }
            }
        }

        PaginatedPhotoGrid(
            title = if (selected == PhotoQuickFilter.ALL) "All Photos" else selected.label,
            subtitle = null,
            filter = selected.filter,
            appState = appState,
            onBack = null,
        )
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PaginatedPhotoGrid(
    title: String,
    subtitle: String?,
    filter: PhotoFilter,
    appState: AppState,
    onBack: (() -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    val gridState = rememberLazyGridState()
    val sortOrder = appState.settings.photoSort

    var photos by remember(filter, sortOrder) { mutableStateOf<List<PhotoSummary>>(emptyList()) }
    var nextCursor by remember(filter, sortOrder) { mutableStateOf<String?>(null) }
    var isLoading by remember(filter, sortOrder) { mutableStateOf(false) }
    var isLoadingMore by remember(filter, sortOrder) { mutableStateOf(false) }
    var errorMessage by remember(filter, sortOrder) { mutableStateOf<String?>(null) }

    LaunchedEffect(filter, sortOrder) {
        val baseUrl = appState.settings.serverUrl
        if (baseUrl.isBlank()) return@LaunchedEffect
        isLoading = true
        errorMessage = null
        try {
            val page = appState.api.listPhotos(
                baseUrl = baseUrl,
                token = appState.settings.deviceToken,
                filter = filter,
                cursor = null,
                limit = 100,
                sort = sortOrder.apiValue,
            )
            photos = page.items.filter { it.pickFlag != -1 }
            nextCursor = page.nextCursor
        } catch (e: Exception) {
            errorMessage = e.message ?: "Failed to load photos"
        } finally {
            isLoading = false
        }
    }

    val shouldLoadMore by remember {
        derivedStateOf {
            val total = gridState.layoutInfo.totalItemsCount
            val lastVisible = gridState.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            total > 0 && lastVisible >= total - 15
        }
    }

    LaunchedEffect(shouldLoadMore, nextCursor, isLoadingMore, isLoading) {
        val cursor = nextCursor ?: return@LaunchedEffect
        if (!shouldLoadMore || isLoadingMore || isLoading) return@LaunchedEffect
        isLoadingMore = true
        try {
            val page = appState.api.listPhotos(
                baseUrl = appState.settings.serverUrl,
                token = appState.settings.deviceToken,
                filter = filter,
                cursor = cursor,
                limit = 100,
                sort = sortOrder.apiValue,
            )
            val existingIds = photos.asSequence().map { it.id }.toHashSet()
            val added = page.items.filter { it.pickFlag != -1 && it.id !in existingIds }
            photos = photos + added
            nextCursor = page.nextCursor
        } catch (_: Exception) {
            // Keep existing items on transient paging errors
        } finally {
            isLoadingMore = false
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioColors.Bg),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 42.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (onBack != null) {
                OutlinedButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, "Back", modifier = Modifier.size(18.dp))
                }
            }

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    color = StudioColors.TextPrimary,
                    fontSize = 26.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
                val info = subtitle ?: if (photos.isNotEmpty()) {
                    "${photos.size}${if (nextCursor != null) "+" else ""} photos loaded"
                } else null
                if (info != null) {
                    Text(
                        text = info,
                        color = StudioColors.TextSecondary,
                        fontSize = 13.sp,
                    )
                }
            }

            OutlinedButton(onClick = { appState.settings.photoSort = sortOrder.next() }) {
                Icon(Icons.Rounded.SwapVert, null, modifier = Modifier.size(16.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text(sortOrder.shortLabel, fontSize = 13.sp)
            }

            OutlinedButton(
                onClick = {
                    appState.startShuffledSlideshow(
                        title = title,
                        filter = filter,
                        fallbackPhotos = photos,
                    )
                },
                enabled = photos.isNotEmpty() && !appState.isStartingShuffle,
            ) {
                Icon(Icons.Rounded.Shuffle, null, modifier = Modifier.size(16.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text("Shuffle", fontSize = 13.sp)
            }

            Button(
                onClick = {
                    appState.openViewer(
                        title = title,
                        photos = photos,
                        startIndex = 0,
                        autoStartSlideshow = true,
                        filter = filter,
                        nextCursor = nextCursor,
                    )
                },
                enabled = photos.isNotEmpty(),
                colors = ButtonDefaults.colors(
                    containerColor = StudioColors.Amber,
                    contentColor = Color(0xFF12100C),
                    focusedContainerColor = Color(0xFFFBBF24),
                    focusedContentColor = Color(0xFF12100C),
                ),
            ) {
                Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(16.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text("Slideshow", fontWeight = FontWeight.Bold, fontSize = 13.sp)
            }
        }

        when {
            isLoading && photos.isEmpty() -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("Loading photos…", color = StudioColors.TextSecondary, fontSize = 16.sp)
                }
            }
            errorMessage != null && photos.isEmpty() -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Text(errorMessage.orEmpty(), color = StudioColors.Rose, fontSize = 15.sp)
                        OutlinedButton(onClick = {
                            scope.launch {
                                appState.loadCatalog()
                            }
                        }) {
                            Text("Retry")
                        }
                    }
                }
            }
            photos.isEmpty() -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("No photos match this filter.", color = StudioColors.TextSecondary, fontSize = 16.sp)
                }
            }
            else -> {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(5),
                    state = gridState,
                    contentPadding = PaddingValues(horizontal = 42.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    itemsIndexed(photos, key = { _, p -> p.id }) { index, photo ->
                        PhotoCard(
                            photo = photo,
                            baseUrl = appState.settings.serverUrl,
                            isFavorited = appState.isFavorited(photo),
                            onClick = {
                                appState.openViewer(
                                    title = title,
                                    photos = photos,
                                    startIndex = index,
                                    autoStartSlideshow = false,
                                    filter = filter,
                                    nextCursor = nextCursor,
                                )
                            },
                        )
                    }
                }
            }
        }
    }
}
