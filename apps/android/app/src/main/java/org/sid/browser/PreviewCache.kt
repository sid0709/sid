package org.sid.browser

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import kotlin.math.max
import kotlin.math.roundToInt

/** Small pictures of pages for the tab switcher. */
internal object PreviewCache {
    private const val WIDTH = 360

    /** Draws the view into a small bitmap, or returns null when it has no size yet. */
    fun capture(view: View): Bitmap? {
        val width = view.width
        val height = view.height
        if (width <= 0 || height <= 0) return null
        val scale = WIDTH.toFloat() / width
        val bitmap = Bitmap.createBitmap(WIDTH, max(1, (height * scale).roundToInt()), Bitmap.Config.RGB_565)
        val canvas = Canvas(bitmap)
        canvas.scale(scale, scale)
        return try {
            view.draw(canvas)
            bitmap
        } catch (error: RuntimeException) {
            null
        }
    }
}
