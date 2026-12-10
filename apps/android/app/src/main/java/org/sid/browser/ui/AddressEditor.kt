package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R

/**
 * The address being typed, as the design's omnibox draws its input row (`.omni-in`): a 50 dp field with a magnifier, the
 * text, a clear button and a ring in the brand colour, and "Cancel" beside it. The whole address is selected when it
 * opens. Which text is an address and which a search is the bridge's call; this only hands the text over on Go.
 */
@Composable
internal fun AddressEditRow(
    field: TextFieldValue,
    onFieldChange: (TextFieldValue) -> Unit,
    onSubmit: (String) -> Unit,
    onStopEditing: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val requester = remember { FocusRequester() }
    LaunchedEffect(Unit) { requester.requestFocus() }
    val selection = TextSelectionColors(handleColor = sid.brand, backgroundColor = sid.brand.copy(alpha = 0.4f))
    Row(
        modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .height(50.dp)
                .clip(CircleShape)
                .background(sid.pill)
                .border(2.dp, sid.brand.copy(alpha = 0.6f), CircleShape)
                .padding(start = 16.dp, end = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SidIcon("search", size = 20.dp, tint = sid.muted)
            CompositionLocalProvider(LocalTextSelectionColors provides selection) {
                BasicTextField(
                    value = field,
                    onValueChange = onFieldChange,
                    singleLine = true,
                    textStyle = TextStyle(color = sid.ink, fontSize = 16.5.sp),
                    cursorBrush = SolidColor(sid.ink),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { onSubmit(field.text) }),
                    modifier = Modifier.weight(1f).focusRequester(requester),
                    decorationBox = { inner ->
                        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterStart) {
                            if (field.text.isEmpty()) {
                                ChromeText(
                                    text = stringResource(R.string.address_hint),
                                    size = 16.5f,
                                    color = sid.muted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            inner()
                        }
                    },
                )
            }
            if (field.text.isNotEmpty()) {
                val clear = stringResource(R.string.address_clear)
                Box(
                    Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .chromeClickable { onFieldChange(TextFieldValue("")) }
                        .semantics { contentDescription = clear },
                    contentAlignment = Alignment.Center,
                ) { SidIcon("x", size = 18.dp, tint = sid.muted) }
            }
        }
        Box(
            Modifier.height(44.dp).chromeClickable(onClick = onStopEditing).padding(horizontal = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            ChromeText(stringResource(R.string.common_cancel), 14f, weight = 650, color = sid.accent, maxLines = 1)
        }
    }
}
