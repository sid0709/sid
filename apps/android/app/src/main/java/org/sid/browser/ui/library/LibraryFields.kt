package org.sid.browser.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

/** The search field under the tabs: its [value], what changes it and what it says while it is empty. */
internal class LibrarySearch(val value: String, val onChange: (String) -> Unit, val placeholder: String)

/** The text of a field: 16 sp, the ink colour (the design's `.lib-search input`). */
@Composable
internal fun fieldTextStyle(): TextStyle = TextStyle(color = sid.ink, fontSize = 16.sp)

/** What a field says while it is empty. */
@Composable
internal fun FieldHint(text: String) = LibText(text, 16f, color = sid.muted)

/**
 * The design's rounded field (`.lib-search`): 42 dp high, on the wash colour, with an [icon] in front, the text field
 * in [field] and whatever [end] puts after it.
 */
@Composable
internal fun PillFrame(
    icon: String,
    modifier: Modifier = Modifier,
    end: @Composable () -> Unit = {},
    field: @Composable BoxScope.() -> Unit,
) {
    Row(
        modifier
            .fillMaxWidth()
            .height(42.dp)
            .clip(RoundedCornerShape(21.dp))
            .background(sid.wash)
            .padding(start = 14.dp, end = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon(icon, size = 18.dp, tint = sid.muted)
        Box(Modifier.weight(1f).padding(end = 10.dp), contentAlignment = Alignment.CenterStart, content = field)
        end()
    }
}

/** The round button that empties a field. */
@Composable
internal fun ClearButton(label: String, onClick: () -> Unit) {
    Box(
        Modifier
            .size(34.dp)
            .tappable(Color.Transparent, sid.pill, CircleShape, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        SidIcon("x", size = 16.dp, tint = sid.muted)
    }
}

/** The search field of a library page; its keyboard button hides the keyboard. */
@Composable
internal fun LibrarySearchBar(search: LibrarySearch, modifier: Modifier = Modifier) {
    val focus = LocalFocusManager.current
    PillFrame(
        icon = "search",
        modifier = modifier,
        end = {
            if (search.value.isNotEmpty()) ClearButton(stringResource(R.string.library_clear_search)) { search.onChange("") }
        },
    ) {
        BasicTextField(
            value = search.value,
            onValueChange = search.onChange,
            modifier = Modifier.fillMaxWidth().semantics { contentDescription = search.placeholder },
            singleLine = true,
            textStyle = fieldTextStyle(),
            cursorBrush = SolidColor(sid.ink),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (search.value.isEmpty()) FieldHint(search.placeholder)
                    inner()
                }
            },
        )
    }
}
