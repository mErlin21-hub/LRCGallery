package com.lrcgallery.tv.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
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
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.ui.components.detectPhysicalDisplaySize
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.launch
import java.text.NumberFormat

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SettingsScreen(appState: AppState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val (surfaceW, surfaceH) = remember(context) { detectPhysicalDisplaySize(context) }
    val settings = appState.settings
    val numFmt = NumberFormat.getIntegerInstance()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioColors.Bg)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 42.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(22.dp),
    ) {
        Text(
            text = "Settings",
            color = StudioColors.TextPrimary,
            fontSize = 30.sp,
            fontWeight = FontWeight.Bold,
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            // Server Card
            Column(
                modifier = Modifier
                    .weight(1f)
                    .background(StudioColors.Surface, RoundedCornerShape(16.dp))
                    .border(1.dp, StudioColors.Border, RoundedCornerShape(16.dp))
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    text = "Server Connection",
                    color = StudioColors.Amber,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 1.sp,
                )
                InfoRow("Address", settings.serverUrl)
                InfoRow("Server Version", appState.serverVersion.ifBlank { "—" })
                InfoRow("Catalog Size", "${numFmt.format(appState.totalPhotos)} photos")
                InfoRow("Events", "${appState.folders.size} folders")
                InfoRow("Viewer Output", "${surfaceW}×${surfaceH} (Native)")
                appState.currentUser?.let {
                    InfoRow("Signed In As", it.displayName)
                }

                Spacer(modifier = Modifier.height(6.dp))

                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Button(
                        onClick = { scope.launch { appState.loadCatalog() } },
                        colors = ButtonDefaults.colors(
                            containerColor = StudioColors.Amber,
                            contentColor = Color(0xFF12100C),
                            focusedContainerColor = Color(0xFFFBBF24),
                            focusedContentColor = Color(0xFF12100C),
                        ),
                    ) {
                        Text(if (appState.isLoadingCatalog) "Refreshing…" else "Refresh Library", fontWeight = FontWeight.Bold)
                    }
                    OutlinedButton(onClick = { appState.disconnect() }) {
                        Text("Disconnect", color = StudioColors.Rose)
                    }
                }
            }

            // Slideshow & Browsing Card
            Column(
                modifier = Modifier
                    .weight(1f)
                    .background(StudioColors.Surface, RoundedCornerShape(16.dp))
                    .border(1.dp, StudioColors.Border, RoundedCornerShape(16.dp))
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Slideshow & Browsing",
                    color = StudioColors.Amber,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 1.sp,
                )
                SettingCycleRow("Default Photo Sort", settings.photoSort.label) {
                    settings.photoSort = settings.photoSort.next()
                }
                SettingCycleRow("Transition", settings.slideshowTransition.label) {
                    settings.slideshowTransition = settings.slideshowTransition.next()
                }
                SettingCycleRow("Slide Duration", settings.slideshowInterval.label) {
                    settings.slideshowInterval = settings.slideshowInterval.next()
                }
                SettingCycleRow("Playback Order", settings.slideshowOrder.label) {
                    settings.slideshowOrder = settings.slideshowOrder.next()
                }
                SettingCycleRow("Info Overlay", settings.slideshowOverlay.label) {
                    settings.slideshowOverlay = settings.slideshowOverlay.next()
                }
            }
        }
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, color = StudioColors.TextSecondary, fontSize = 14.sp)
        Text(value, color = StudioColors.TextPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun SettingCycleRow(
    label: String,
    value: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, color = StudioColors.TextSecondary, fontSize = 14.sp)
        OutlinedButton(onClick = onClick) {
            Text(value, fontSize = 13.sp)
        }
    }
}
