package com.lrcgallery.tv.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.Collections
import androidx.compose.material.icons.rounded.Search
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Border
import androidx.tv.material3.Card
import androidx.tv.material3.CardDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import com.lrcgallery.tv.model.CollectionItem
import com.lrcgallery.tv.model.PhotoFilter
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.delay

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun CollectionsSearchScreen(
    appState: AppState,
    query: String,
    onQueryChange: (String) -> Unit,
    onSelectCollection: (CollectionItem) -> Unit,
) {
    var debouncedQuery by remember { mutableStateOf(query.trim()) }
    var searchFocused by remember { mutableStateOf(false) }

    LaunchedEffect(query) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) {
            debouncedQuery = ""
            return@LaunchedEffect
        }
        delay(350)
        debouncedQuery = trimmed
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
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier
                    .weight(1f)
                    .background(StudioColors.SurfaceHi, RoundedCornerShape(10.dp))
                    .border(
                        width = if (searchFocused) 2.dp else 1.dp,
                        color = if (searchFocused) StudioColors.Amber else StudioColors.Border,
                        shape = RoundedCornerShape(10.dp),
                    )
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Search,
                    contentDescription = null,
                    tint = StudioColors.TextSecondary,
                    modifier = Modifier.size(20.dp),
                )
                Box(modifier = Modifier.weight(1f)) {
                    if (query.isEmpty()) {
                        Text(
                            text = "Search photos, places, lenses, keywords…",
                            color = StudioColors.TextMuted,
                            fontSize = 15.sp,
                        )
                    }
                    BasicTextField(
                        value = query,
                        onValueChange = onQueryChange,
                        singleLine = true,
                        textStyle = TextStyle(color = Color.White, fontSize = 16.sp),
                        cursorBrush = SolidColor(StudioColors.Amber),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { searchFocused = it.isFocused },
                    )
                }
            }

            if (query.isNotEmpty()) {
                OutlinedButton(onClick = { onQueryChange("") }) {
                    Icon(Icons.Rounded.Clear, "Clear", modifier = Modifier.size(18.dp))
                }
            }
        }

        if (debouncedQuery.isNotEmpty()) {
            PaginatedPhotoGrid(
                title = "Results for “$debouncedQuery”",
                subtitle = null,
                filter = PhotoFilter(query = debouncedQuery),
                appState = appState,
                onBack = null,
            )
        } else {
            Text(
                text = "Collections",
                color = StudioColors.TextPrimary,
                fontSize = 26.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(horizontal = 42.dp, vertical = 6.dp),
            )

            if (appState.collections.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        text = "No collections synced. Use Search above to find photos.",
                        color = StudioColors.TextSecondary,
                        fontSize = 15.sp,
                    )
                }
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(4),
                    contentPadding = PaddingValues(horizontal = 42.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(18.dp),
                    verticalArrangement = Arrangement.spacedBy(18.dp),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    items(appState.collections, key = { it.id }) { item ->
                        Card(
                            onClick = { onSelectCollection(item) },
                            shape = CardDefaults.shape(RoundedCornerShape(12.dp)),
                            scale = CardDefaults.scale(focusedScale = 1.04f),
                            border = CardDefaults.border(
                                focusedBorder = Border(
                                    border = BorderStroke(2.5.dp, StudioColors.Amber),
                                    shape = RoundedCornerShape(12.dp),
                                )
                            ),
                            colors = CardDefaults.colors(containerColor = StudioColors.Surface),
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(132.dp),
                        ) {
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .padding(18.dp),
                                verticalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Icon(
                                        imageVector = if (item.isSmart) Icons.Rounded.AutoAwesome else Icons.Rounded.Collections,
                                        contentDescription = null,
                                        tint = StudioColors.Amber,
                                        modifier = Modifier.size(24.dp),
                                    )
                                    Text(
                                        text = item.photoCount.toString(),
                                        color = StudioColors.TextSecondary,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                }
                                Column {
                                    Text(
                                        text = item.name,
                                        color = Color.White,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Spacer(modifier = Modifier.height(2.dp))
                                    Text(
                                        text = if (item.isSmart) "Smart Collection" else "Collection",
                                        color = StudioColors.TextMuted,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
