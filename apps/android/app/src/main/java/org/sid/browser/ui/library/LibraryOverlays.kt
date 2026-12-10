package org.sid.browser.ui.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

/** A message over the list (the design's `toast(msg)`). */
internal class LibraryToast(val text: String)

/**
 * What a library page draws over its list: one sheet at a time (the design's `openSheet`) and a toast. The page keeps
 * the two of them in [SheetHost] and [ToastHost], so a sheet can slide away after the screen that opened it moved on.
 */
@Stable
internal class LibraryOverlays {
    var sheet by mutableStateOf<LibrarySheet?>(null)
        private set
    var toast by mutableStateOf<LibraryToast?>(null)
        private set

    fun open(sheet: LibrarySheet) {
        this.sheet = sheet
    }

    fun closeSheet() {
        sheet = null
    }

    fun showToast(text: String) {
        toast = LibraryToast(text)
    }

    fun dismissToast(shown: LibraryToast) {
        if (toast === shown) toast = null
    }
}

@Composable
internal fun rememberLibraryOverlays(): LibraryOverlays = remember { LibraryOverlays() }
