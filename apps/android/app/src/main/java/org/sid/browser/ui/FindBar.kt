package org.sid.browser.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import org.sid.browser.FindState
import org.sid.browser.R

/**
 * The bar for find in page (`.findbar`): a field with "2/7" in it, previous, next and Done, on the chrome colour with a
 * hairline above it. It slides up as the design's bar does (.32 s on the `--ease` curve) and takes the keyboard.
 */
@Composable
internal fun FindBar(
    state: FindState,
    onQuery: (String) -> Unit,
    onStep: (forward: Boolean) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val requester = remember { FocusRequester() }
    val slide = remember { Animatable(1.1f) }
    LaunchedEffect(Unit) { requester.requestFocus() }
    LaunchedEffect(Unit) { slide.animateTo(0f, tween(320, easing = SheetEase)) }
    val hasMatches = state.count > 0
    Column(
        modifier
            .fillMaxWidth()
            .graphicsLayer { translationY = slide.value * size.height }
            .background(sid.chromeSolid),
    ) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(sid.line))
        Row(
            Modifier
                .fillMaxWidth()
                .padding(start = 10.dp, top = 10.dp, end = 10.dp)
                .aboveSystemBar()
                .padding(bottom = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FindField(state, onQuery, onSearch = { onStep(true) }, requester, Modifier.weight(1f))
            FindButton("chev-u", stringResource(R.string.find_previous), hasMatches) { onStep(false) }
            FindButton("chev-d", stringResource(R.string.find_next), hasMatches) { onStep(true) }
            FindDone(onClose)
        }
    }
}

/** The pill with the search icon, the words and the count (`.fi`): 44 dp tall, the count at its end. */
@Composable
private fun FindField(
    state: FindState,
    onQuery: (String) -> Unit,
    onSearch: () -> Unit,
    requester: FocusRequester,
    modifier: Modifier,
) {
    val hint = stringResource(R.string.find_hint)
    val selection = TextSelectionColors(handleColor = sid.brand, backgroundColor = sid.brand.copy(alpha = 0.4f))
    Row(
        modifier.height(44.dp).clip(CircleShape).background(sid.pill).padding(start = 14.dp, end = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon("search", size = 18.dp, tint = sid.muted)
        CompositionLocalProvider(LocalTextSelectionColors provides selection) {
            BasicTextField(
                value = state.query,
                onValueChange = onQuery,
                singleLine = true,
                textStyle = sheetStyle(16f, sid.ink),
                cursorBrush = SolidColor(sid.ink),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onSearch() }),
                modifier = Modifier.weight(1f).focusRequester(requester).semantics { contentDescription = hint },
                decorationBox = { inner ->
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterStart) {
                        if (state.query.isEmpty()) SheetText(hint, 16f, Modifier.clearAndSetSemantics { }, color = sid.muted, maxLines = 1)
                        inner()
                    }
                },
            )
        }
        if (state.query.isNotEmpty()) {
            val count = if (state.count > 0) {
                stringResource(R.string.find_count, state.ordinal, state.count)
            } else {
                stringResource(R.string.find_none)
            }
            SheetText(count, 12.5f, Modifier.padding(end = 6.dp), color = sid.muted, maxLines = 1, tabular = true)
        }
    }
}

/** A round 44 dp button with an icon (`.fb`); without matches it stays, faded to .32. */
@Composable
private fun FindButton(icon: String, description: String, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .size(44.dp)
            .alpha(if (enabled) 1f else .32f)
            .sheetTap(onClick, enabled, shape = CircleShape)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) { SidIcon(icon) }
}

/** The word at the end of the bar (`.fb.txt`): it closes the bar. */
@Composable
private fun FindDone(onClose: () -> Unit) {
    val description = stringResource(R.string.find_close)
    Box(
        Modifier
            .height(44.dp)
            .sheetTap(onClose, shape = CircleShape)
            .padding(horizontal = 12.dp)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) { SheetText(stringResource(R.string.common_done), 14f, color = sid.accent, weight = 650, maxLines = 1) }
}
