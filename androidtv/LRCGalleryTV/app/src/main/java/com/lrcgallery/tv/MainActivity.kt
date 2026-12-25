package com.lrcgallery.tv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import coil.Coil
import coil.compose.LocalImageLoader
import com.lrcgallery.tv.data.ApiClient
import com.lrcgallery.tv.data.AppSettings
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.state.ConnectionState
import com.lrcgallery.tv.ui.screens.MainTvShell
import com.lrcgallery.tv.ui.screens.OnboardingScreen
import com.lrcgallery.tv.ui.theme.LRCGalleryTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val intentServerUrl = intent?.getStringExtra("server_url")

        setContent {
            val context = LocalContext.current
            val scope = rememberCoroutineScope()
            val settings = remember { AppSettings(context.applicationContext) }
            val api = remember { ApiClient() }
            val appState = remember { AppState(settings, api, scope) }
            val imageLoader = remember {
                api.buildImageLoader(context.applicationContext) { settings.deviceToken }
            }

            LaunchedEffect(imageLoader) {
                Coil.setImageLoader(imageLoader)
            }

            LaunchedEffect(intentServerUrl) {
                appState.bootstrapIfConfigured(intentServerUrl)
            }

            @Suppress("DEPRECATION")
            CompositionLocalProvider(LocalImageLoader provides imageLoader) {
                LRCGalleryTheme {
                    when (appState.connectionState) {
                        ConnectionState.Connected -> MainTvShell(appState)
                        else -> OnboardingScreen(appState)
                    }
                }
            }
        }
    }
}
