package com.lrcgallery.tv.ui.components

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Detects the TV's actual physical panel/HDMI display mode (e.g. 3840x2160)
 * even when Android TV overrides the UI window framebuffer to 1920x1080.
 */
@Suppress("DEPRECATION")
fun detectPhysicalDisplaySize(context: Context): Pair<Int, Int> {
    val display = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        (context as? Activity)?.display
            ?: context.getSystemService(WindowManager::class.java)?.defaultDisplay
    } else {
        (context.getSystemService(Context.WINDOW_SERVICE) as? WindowManager)?.defaultDisplay
    }

    if (display != null) {
        val active = display.mode
        val supported = display.supportedModes ?: emptyArray()
        val best = supported.maxByOrNull { it.physicalWidth.toLong() * it.physicalHeight.toLong() } ?: active
        if (best != null && best.physicalWidth > 0 && best.physicalHeight > 0) {
            return best.physicalWidth to best.physicalHeight
        }
    }
    return 1920 to 1080
}

/**
 * Dedicated hardware-accelerated SurfaceView locked to the TV's physical resolution
 * (e.g. 3840x2160) so photos bypass Android TV's 1080p UI layer and composite directly
 * onto the 4K panel via SurfaceFlinger / Hardware Composer.
 */
class Photo4KSurfaceView(
    context: Context,
    private val surfaceWidth: Int,
    private val surfaceHeight: Int,
) : SurfaceView(context), SurfaceHolder.Callback {

    private val drawPaint = Paint(
        Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG
    )
    private val srcRect = Rect()
    private val dstRect = RectF()
    private val lock = Any()

    private var lastCurrent: Bitmap? = null
    private var lastPrevious: Bitmap? = null
    private var lastAlpha: Float = 1f
    private var lastCropFill: Boolean = false
    private var lastZoom: Float = 1f
    private var lastPanOffsetPx: Float = 0f

    init {
        setZOrderOnTop(false)
        setZOrderMediaOverlay(false)
        holder.addCallback(this)
        holder.setFormat(PixelFormat.RGBA_8888)
        holder.setFixedSize(surfaceWidth, surfaceHeight)
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        renderLastFrame()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        renderLastFrame()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        // Leave bitmap ownership to FullScreenViewerOverlay; clear local references
        synchronized(lock) {
            lastCurrent = null
            lastPrevious = null
        }
    }

    fun clearReferences() {
        synchronized(lock) {
            lastCurrent = null
            lastPrevious = null
        }
    }

    fun renderLastFrame() {
        val cur: Bitmap?
        val prev: Bitmap?
        val alpha: Float
        val crop: Boolean
        val zoom: Float
        val pan: Float
        synchronized(lock) {
            cur = lastCurrent
            prev = lastPrevious
            alpha = lastAlpha
            crop = lastCropFill
            zoom = lastZoom
            pan = lastPanOffsetPx
        }
        drawToSurface(cur, prev, alpha, crop, zoom, pan)
    }

    fun renderFrame(
        current: Bitmap?,
        previous: Bitmap?,
        crossfadeAlpha: Float,
        cropFill: Boolean,
        zoom: Float = 1f,
        panOffsetPx: Float = 0f,
    ) {
        synchronized(lock) {
            lastCurrent = current
            lastPrevious = previous
            lastAlpha = crossfadeAlpha.coerceIn(0f, 1f)
            lastCropFill = cropFill
            lastZoom = zoom.coerceAtLeast(1f)
            lastPanOffsetPx = panOffsetPx
        }
        drawToSurface(current, previous, crossfadeAlpha.coerceIn(0f, 1f), cropFill, zoom.coerceAtLeast(1f), panOffsetPx)
    }

    private fun drawToSurface(
        current: Bitmap?,
        previous: Bitmap?,
        crossfadeAlpha: Float,
        cropFill: Boolean,
        zoom: Float,
        panOffsetPx: Float,
    ) {
        if (!holder.surface.isValid) return

        var canvas: Canvas? = null
        try {
            canvas = try {
                holder.lockHardwareCanvas()
            } catch (_: Throwable) {
                holder.lockCanvas()
            } ?: return

            val cw = canvas.width.toFloat().coerceAtLeast(1f)
            val ch = canvas.height.toFloat().coerceAtLeast(1f)
            canvas.drawColor(Color.BLACK)

            if (previous != null && !previous.isRecycled && crossfadeAlpha < 1f) {
                drawBitmapScaled(
                    canvas = canvas,
                    bitmap = previous,
                    canvasW = cw,
                    canvasH = ch,
                    cropFill = cropFill,
                    zoom = 1f,
                    panOffsetPx = 0f,
                    alpha = 255,
                )
            }

            if (current != null && !current.isRecycled) {
                val alphaByte = (crossfadeAlpha * 255f).roundToInt().coerceIn(0, 255)
                drawBitmapScaled(
                    canvas = canvas,
                    bitmap = current,
                    canvasW = cw,
                    canvasH = ch,
                    cropFill = cropFill,
                    zoom = zoom,
                    panOffsetPx = panOffsetPx,
                    alpha = alphaByte,
                )
            }
        } catch (_: Throwable) {
            // Surface may have been torn down between validity check and lock/post
        } finally {
            if (canvas != null) {
                try {
                    holder.unlockCanvasAndPost(canvas)
                } catch (_: Throwable) {
                }
            }
        }
    }

    private fun drawBitmapScaled(
        canvas: Canvas,
        bitmap: Bitmap,
        canvasW: Float,
        canvasH: Float,
        cropFill: Boolean,
        zoom: Float,
        panOffsetPx: Float,
        alpha: Int,
    ) {
        val bw = bitmap.width.toFloat().coerceAtLeast(1f)
        val bh = bitmap.height.toFloat().coerceAtLeast(1f)

        val baseScale = if (cropFill) {
            max(canvasW / bw, canvasH / bh)
        } else {
            kotlin.math.min(canvasW / bw, canvasH / bh)
        }
        val effectiveScale = if (cropFill) baseScale * zoom else baseScale

        val drawW = bw * effectiveScale
        val drawH = bh * effectiveScale

        val maxPanX = max(0f, (drawW - canvasW) / 2f)
        val clampedPanX = if (cropFill) panOffsetPx.coerceIn(-maxPanX, maxPanX) else 0f

        val left = (canvasW - drawW) / 2f + clampedPanX
        val top = (canvasH - drawH) / 2f

        srcRect.set(0, 0, bitmap.width, bitmap.height)
        dstRect.set(left, top, left + drawW, top + drawH)
        drawPaint.alpha = alpha
        canvas.drawBitmap(bitmap, srcRect, dstRect, drawPaint)
    }
}
