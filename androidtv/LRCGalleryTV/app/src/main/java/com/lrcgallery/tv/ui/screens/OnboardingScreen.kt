package com.lrcgallery.tv.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Camera
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text
import com.lrcgallery.tv.state.AppState
import com.lrcgallery.tv.state.ConnectionState
import com.lrcgallery.tv.ui.theme.StudioColors
import kotlinx.coroutines.launch

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun OnboardingScreen(appState: AppState) {
    val scope = rememberCoroutineScope()
    var urlText by remember {
        mutableStateOf(appState.settings.serverUrl.ifBlank { "http://192.168.1.10:8090" })
    }
    var fieldFocused by remember { mutableStateOf(false) }

    val state = appState.connectionState

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.radialGradient(
                    colors = listOf(Color(0xFF1A1510), StudioColors.Bg),
                    radius = 1100f,
                )
            ),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 680.dp)
                .background(StudioColors.Surface, RoundedCornerShape(20.dp))
                .border(1.dp, StudioColors.Border, RoundedCornerShape(20.dp))
                .padding(horizontal = 44.dp, vertical = 38.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Camera,
                    contentDescription = null,
                    tint = StudioColors.Amber,
                    modifier = Modifier.size(30.dp),
                )
                Text(
                    text = "LRCGALLERY 4K",
                    color = StudioColors.Amber,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 2.sp,
                )
            }

            when (state) {
                is ConnectionState.Pairing -> {
                    Text(
                        text = "Pair Your Google TV",
                        color = StudioColors.TextPrimary,
                        fontSize = 30.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "Open LRCGallery in your browser, go to Settings → Connected TVs, and enter this code:",
                        color = StudioColors.TextSecondary,
                        fontSize = 15.sp,
                    )
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(StudioColors.SurfaceHi, RoundedCornerShape(14.dp))
                            .border(BorderStroke(1.dp, StudioColors.Amber.copy(alpha = 0.5f)), RoundedCornerShape(14.dp))
                            .padding(vertical = 22.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = state.code.userCode,
                            color = StudioColors.Amber,
                            fontSize = 44.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            letterSpacing = 6.sp,
                        )
                    }
                    Text(
                        text = "Waiting for approval…",
                        color = StudioColors.TextMuted,
                        fontSize = 14.sp,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        OutlinedButton(onClick = { appState.restartPairing() }) {
                            Text("New Code")
                        }
                        OutlinedButton(onClick = { appState.cancelPairing() }) {
                            Text("Cancel")
                        }
                    }
                }

                ConnectionState.Connecting -> {
                    Text(
                        text = "Connecting…",
                        color = StudioColors.TextPrimary,
                        fontSize = 28.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "Reaching ${appState.settings.serverUrl}",
                        color = StudioColors.TextSecondary,
                        fontSize = 15.sp,
                    )
                }

                else -> {
                    Text(
                        text = "Connect to Your Server",
                        color = StudioColors.TextPrimary,
                        fontSize = 30.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "Enter your self-hosted LRCGallery address on your local network.",
                        color = StudioColors.TextSecondary,
                        fontSize = 15.sp,
                    )

                    if (state is ConnectionState.Error) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(StudioColors.Rose.copy(alpha = 0.14f), RoundedCornerShape(10.dp))
                                .border(1.dp, StudioColors.Rose.copy(alpha = 0.45f), RoundedCornerShape(10.dp))
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.ErrorOutline,
                                contentDescription = null,
                                tint = StudioColors.Rose,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = state.message,
                                color = Color(0xFFFFD5DC),
                                fontSize = 13.sp,
                            )
                        }
                    }

                    BasicTextField(
                        value = urlText,
                        onValueChange = { urlText = it },
                        singleLine = true,
                        textStyle = TextStyle(
                            color = Color.White,
                            fontSize = 18.sp,
                            fontFamily = FontFamily.Monospace,
                        ),
                        cursorBrush = SolidColor(StudioColors.Amber),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Uri,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(
                            onDone = { scope.launch { appState.connect(urlText) } }
                        ),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { fieldFocused = it.isFocused }
                            .background(StudioColors.SurfaceHi, RoundedCornerShape(10.dp))
                            .border(
                                width = if (fieldFocused) 2.dp else 1.dp,
                                color = if (fieldFocused) StudioColors.Amber else StudioColors.Border,
                                shape = RoundedCornerShape(10.dp),
                            )
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                    )

                    Spacer(modifier = Modifier.height(2.dp))

                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        Button(
                            onClick = { scope.launch { appState.connect(urlText) } },
                            colors = ButtonDefaults.colors(
                                containerColor = StudioColors.Amber,
                                contentColor = Color(0xFF12100C),
                                focusedContainerColor = Color(0xFFFBBF24),
                                focusedContentColor = Color(0xFF12100C),
                            ),
                        ) {
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Connect", fontWeight = FontWeight.Bold)
                            Spacer(modifier = Modifier.width(6.dp))
                        }
                    }
                }
            }
        }
    }
}
