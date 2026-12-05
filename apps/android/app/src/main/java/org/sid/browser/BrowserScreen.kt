package org.sid.browser

import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

@Composable
internal fun BrowserScreen(browser: BrowserStore) {
    val state = browser.state
    val tab = state.active
    var address by remember(tab?.id) { mutableStateOf(tab?.address.visible()) }
    var editing by remember { mutableStateOf(false) }
    var menuOpen by remember { mutableStateOf(false) }
    var section by remember { mutableStateOf<LibrarySection?>(null) }
    val focus = LocalFocusManager.current

    LaunchedEffect(tab?.address, editing) {
        if (!editing) address = tab?.address.visible()
    }
    BackHandler(tab?.canGoBack == true, onBack = browser::back)

    Surface {
        Column(Modifier.fillMaxSize().systemBarsPadding().imePadding()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
                    state.tabs.forEach { item ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TextButton(onClick = {
                                focus.clearFocus()
                                browser.select(item)
                            }) {
                                Text(item.title, modifier = Modifier.widthIn(max = 114.dp), maxLines = 1, overflow = TextOverflow.Ellipsis,
                                    color = if (item.id == tab?.id) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                            }
                            TextButton(onClick = { browser.close(item) }, contentPadding = PaddingValues(0.dp)) {
                                Text("×")
                            }
                        }
                    }
                }
                TextButton(onClick = { browser.open() }) { Text("+") }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = browser::back, enabled = tab?.canGoBack == true) { Text("‹") }
                TextButton(onClick = browser::forward, enabled = tab?.canGoForward == true) { Text("›") }
                OutlinedTextField(address, { address = it }, Modifier.weight(1f).onFocusChanged { editing = it.isFocused },
                    singleLine = true, placeholder = { Text("Search or enter address") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = {
                        val input = address
                        focus.clearFocus()
                        browser.navigate(input)
                    }))
                TextButton(
                    onClick = browser::toggleBookmark,
                    enabled = tab != null && tab.address != "about:blank",
                ) { Text(if (browser.isBookmarked) "★" else "☆") }
                TextButton(onClick = browser::reload) { Text(if (tab?.loading == true) "×" else "↻") }
                Box {
                    TextButton(onClick = { menuOpen = true }) { Text("⋮") }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        DropdownMenuItem(text = { Text("Bookmarks") }, onClick = {
                            menuOpen = false
                            section = LibrarySection.Bookmarks
                        })
                        DropdownMenuItem(text = { Text("History") }, onClick = {
                            menuOpen = false
                            section = LibrarySection.History
                        })
                    }
                }
            }
            HorizontalDivider()
            if (tab != null) {
                key(tab.id) {
                    AndroidView(factory = {
                        browser.page(tab).also { view -> (view.parent as? ViewGroup)?.removeView(view) }
                    }, modifier = Modifier.fillMaxSize())
                }
            }
            section?.let { current ->
                LibrarySheet(
                    browser = browser,
                    section = current,
                    onOpen = { target ->
                        section = null
                        focus.clearFocus()
                        browser.navigate(target)
                    },
                    onDismiss = { section = null },
                )
            }
        }
    }
}

private fun String?.visible(): String = if (this == "about:blank") "" else orEmpty()
