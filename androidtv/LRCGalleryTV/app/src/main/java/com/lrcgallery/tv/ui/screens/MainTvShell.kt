package com.lrcgallery.tv.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Camera
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.Tab
import androidx.tv.material3.TabDefaults
import androidx.tv.material3.TabRow
import androidx.tv.material3.TabRowDefaults
import androidx.tv.material3.Text
import com.lrcgallery.tv.model.CollectionItem
import com.lrcgallery.tv.model.FolderItem
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.theme.StudioColors
import java.text.NumberFormat

enum class TvTab(val label: String) {
    HOME("Home"),
    EVENTS("Events"),
    PHOTOS("Photos"),
    SEARCH("Search"),
    SETTINGS("Settings"),
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun MainTvShell(appState: AppState) {
    var activeTab by remember { mutableStateOf(TvTab.HOME) }
    var selectedEvent by remember { mutableStateOf<FolderItem?>(null) }
    var selectedCollection by remember { mutableStateOf<CollectionItem?>(null) }

    // Preserved state across drill-downs
    var selectedYear by remember { mutableStateOf<Int?>(null) }
    val eventsGridState = rememberLazyGridState()
    var searchQuery by remember { mutableStateOf("") }

    val activeViewer = appState.activeViewer
    val numberFmt = remember { NumberFormat.getIntegerInstance() }

    BackHandler(enabled = activeViewer == null && (selectedEvent != null || selectedCollection != null)) {
        when {
            selectedEvent != null -> selectedEvent = null
            selectedCollection != null -> selectedCollection = null
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(if (activeViewer == null) StudioColors.Bg else Color.Transparent),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = if (activeViewer == null) 1f else 0f },
        ) {
            // Top Navigation Bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(StudioColors.Bg.copy(alpha = 0.96f))
                    .padding(horizontal = 42.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Camera,
                        contentDescription = null,
                        tint = StudioColors.Amber,
                        modifier = Modifier.size(22.dp),
                    )
                    Text(
                        text = "LRCGallery",
                        color = Color.White,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }

                Spacer(modifier = Modifier.width(28.dp))

                TabRow(
                    selectedTabIndex = activeTab.ordinal,
                    indicator = { tabPositions, doesTabRowHaveFocus ->
                        TabRowDefaults.PillIndicator(
                            currentTabPosition = tabPositions[activeTab.ordinal],
                            doesTabRowHaveFocus = doesTabRowHaveFocus,
                            activeColor = StudioColors.Amber,
                            inactiveColor = StudioColors.SurfaceHi,
                        )
                    },
                ) {
                    TvTab.entries.forEach { tab ->
                        val isSelected = activeTab == tab
                        Tab(
                            selected = isSelected,
                            onFocus = {
                                if (activeTab != tab) {
                                    activeTab = tab
                                    selectedEvent = null
                                    selectedCollection = null
                                }
                            },
                            onClick = {
                                activeTab = tab
                                selectedEvent = null
                                selectedCollection = null
                            },
                            colors = TabDefaults.pillIndicatorTabColors(
                                contentColor = StudioColors.TextSecondary,
                                selectedContentColor = StudioColors.Amber,
                                focusedContentColor = StudioColors.TextPrimary,
                                focusedSelectedContentColor = Color(0xFF12100C),
                            ),
                        ) {
                            Text(
                                text = tab.label,
                                fontSize = 14.sp,
                                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                            )
                        }
                    }
                }

                Spacer(modifier = Modifier.weight(1f))

                if (appState.totalPhotos > 0) {
                    Text(
                        text = "${numberFmt.format(appState.totalPhotos)} photos",
                        color = StudioColors.TextMuted,
                        fontSize = 13.sp,
                    )
                }
            }

            // Main Content Area
            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                val event = selectedEvent
                val collection = selectedCollection

                when {
                    event != null -> {
                        val sub = if (event.year != null && event.year > 0) {
                            "${event.year} · ${event.photoCount} photos"
                        } else {
                            "${event.photoCount} photos"
                        }
                        PaginatedPhotoGrid(
                            title = event.name,
                            subtitle = sub,
                            filter = PhotoFilter(folderId = event.id),
                            appState = appState,
                            onBack = { selectedEvent = null },
                        )
                    }
                    collection != null -> {
                        PaginatedPhotoGrid(
                            title = collection.name,
                            subtitle = "${collection.photoCount} photos",
                            filter = PhotoFilter(collectionId = collection.id),
                            appState = appState,
                            onBack = { selectedCollection = null },
                        )
                    }
                    activeTab == TvTab.HOME -> {
                        HomeScreen(
                            appState = appState,
                            onSelectEvent = { selectedEvent = it },
                            onBrowsePhotos = { activeTab = TvTab.PHOTOS },
                        )
                    }
                    activeTab == TvTab.EVENTS -> {
                        EventsScreen(
                            appState = appState,
                            selectedYear = selectedYear,
                            onSelectYear = { selectedYear = it },
                            gridState = eventsGridState,
                            onSelectEvent = { selectedEvent = it },
                        )
                    }
                    activeTab == TvTab.PHOTOS -> {
                        PhotosScreen(appState = appState)
                    }
                    activeTab == TvTab.SEARCH -> {
                        CollectionsSearchScreen(
                            appState = appState,
                            query = searchQuery,
                            onQueryChange = { searchQuery = it },
                            onSelectCollection = { selectedCollection = it },
                        )
                    }
                    activeTab == TvTab.SETTINGS -> {
                        SettingsScreen(appState = appState)
                    }
                }
            }
        }

        if (activeViewer != null) {
            FullScreenViewerOverlay(
                session = activeViewer,
                appState = appState,
                onClose = { appState.closeViewer() },
            )
        }
    }
}
