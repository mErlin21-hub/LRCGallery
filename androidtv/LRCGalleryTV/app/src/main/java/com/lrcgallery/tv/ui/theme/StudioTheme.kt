package com.lrcgallery.tv.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.darkColorScheme

object StudioColors {
    val Bg = Color(0xFF0A0A0C)
    val Surface = Color(0xFF141419)
    val SurfaceHi = Color(0xFF202027)
    val Border = Color(0xFF2D2D36)
    val Amber = Color(0xFFF59E0B)
    val AmberDim = Color(0xFFB45309)
    val Rose = Color(0xFFF43F5E)
    val TextPrimary = Color(0xFFF8FAFC)
    val TextSecondary = Color(0xFFA1A1AA)
    val TextMuted = Color(0xFF71717A)
}

@OptIn(ExperimentalTvMaterial3Api::class)
private val StudioColorScheme = darkColorScheme(
    primary = StudioColors.Amber,
    onPrimary = Color(0xFF12100C),
    secondary = StudioColors.SurfaceHi,
    onSecondary = StudioColors.TextPrimary,
    background = StudioColors.Bg,
    onBackground = StudioColors.TextPrimary,
    surface = StudioColors.Surface,
    onSurface = StudioColors.TextPrimary,
    surfaceVariant = StudioColors.SurfaceHi,
    onSurfaceVariant = StudioColors.TextSecondary,
    error = StudioColors.Rose,
    onError = Color.White,
)

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun LRCGalleryTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = StudioColorScheme,
        content = content,
    )
}

fun parseHexColor(hex: String?, fallback: Color = StudioColors.Surface): Color {
    if (hex.isNullOrBlank()) return fallback
    return try {
        val cleaned = hex.trim().removePrefix("#")
        val value = cleaned.toLong(16)
        when (cleaned.length) {
            6 -> Color(0xFF000000L or value)
            8 -> Color(value)
            else -> fallback
        }
    } catch (_: Exception) {
        fallback
    }
}
