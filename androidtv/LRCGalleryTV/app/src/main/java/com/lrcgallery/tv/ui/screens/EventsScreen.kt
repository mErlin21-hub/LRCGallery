package com.lrcgallery.tv.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import com.lrcgallery.tv.model.FolderItem
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.components.EventCard
import com.lrcgallery.tv.ui.theme.StudioColors

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun EventsScreen(
    appState: AppState,
    selectedYear: Int?,
    onSelectYear: (Int?) -> Unit,
    gridState: LazyGridState,
    onSelectEvent: (FolderItem) -> Unit,
) {
    val years = remember(appState.folders) {
        appState.folders.mapNotNull { it.year }.filter { it > 0 }.toSortedSet(reverseOrder()).toList()
    }
    val filtered = remember(appState.folders, selectedYear) {
        if (selectedYear == null) appState.folders else appState.folders.filter { it.year == selectedYear }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioColors.Bg),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 42.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Events",
                color = StudioColors.TextPrimary,
                fontSize = 30.sp,
                fontWeight = FontWeight.Bold,
            )
            Spacer(modifier = Modifier.weight(1f))
            Text(
                text = "${filtered.size} events",
                color = StudioColors.TextSecondary,
                fontSize = 14.sp,
            )
        }

        if (years.isNotEmpty()) {
            LazyRow(
                contentPadding = PaddingValues(horizontal = 42.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                item(key = "all") {
                    YearChip(label = "All Years", active = selectedYear == null) { onSelectYear(null) }
                }
                items(years, key = { it }) { yr ->
                    YearChip(label = yr.toString(), active = selectedYear == yr) { onSelectYear(yr) }
                }
            }
        }

        LazyVerticalGrid(
            columns = GridCells.Fixed(4),
            state = gridState,
            contentPadding = PaddingValues(horizontal = 42.dp, vertical = 18.dp),
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(filtered, key = { it.id }) { folder ->
                EventCard(
                    folder = folder,
                    baseUrl = appState.settings.serverUrl,
                    onClick = { onSelectEvent(folder) },
                )
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun YearChip(
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    if (active) {
        Button(
            onClick = onClick,
            colors = ButtonDefaults.colors(
                containerColor = StudioColors.Amber,
                contentColor = Color(0xFF12100C),
                focusedContainerColor = Color(0xFFFBBF24),
                focusedContentColor = Color(0xFF12100C),
            ),
        ) {
            Text(label, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
        }
    } else {
        OutlinedButton(onClick = onClick) {
            Text(label, fontSize = 13.sp)
        }
    }
}
