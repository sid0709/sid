package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.max
import org.sid.browser.R
import uniffi.sid_mobile.MobileSecurity

/**
 * The address bar. Closed, it shows the host and a lock (or "Not secure"); a tap opens it for typing
 * with the whole address selected. Which text is an address and which a search is the bridge's call.
 */
@Composable
internal fun AddressBar(
    host: String,
    security: MobileSecurity,
    editing: Boolean,
    field: TextFieldValue,
    loading: Boolean,
    onFieldChange: (TextFieldValue) -> Unit,
    onStartEditing: () -> Unit,
    onSubmit: (String) -> Unit,
    onStopEditing: () -> Unit,
    onReloadOrStop: () -> Unit,
    modifier: Modifier = Modifier,
    pill: Boolean = false,
    progress: Int? = null,
    gestures: Modifier? = null,
    slide: PillSlide? = null,
) {
    Surface(
        shape = RoundedCornerShape(28.dp),
        color = MaterialTheme.colorScheme.surfaceVariant,
        modifier = modifier.heightIn(min = 48.dp),
    ) {
        if (editing) {
            EditingField(field, onFieldChange, onSubmit, onStopEditing)
        } else if (pill) {
            PillField(host, security, loading, progress, gestures, slide, onStartEditing, onReloadOrStop)
        } else {
            ClosedField(host, security, loading, onStartEditing, onReloadOrStop)
        }
    }
}

/** The pill while a swipe moves between tabs: how far the finger has gone, and the name of the tab coming in. */
internal class PillSlide(val x: Float, val ghost: String, val ghostIsNew: Boolean)

/**
 * The closed pill of a phone: the lock at one end, the reload button at the other and the host between them,
 * centred. The middle takes the pill's gestures; a line along the bottom shows how far the page has loaded.
 */
@Composable
private fun PillField(
    host: String,
    security: MobileSecurity,
    loading: Boolean,
    progress: Int?,
    gestures: Modifier?,
    slide: PillSlide?,
    onStartEditing: () -> Unit,
    onReloadOrStop: () -> Unit,
) {
    var width by remember { mutableFloatStateOf(1f) }
    val editLabel = stringResource(R.string.address_edit)
    val middle = gestures?.semantics {
        role = Role.Button
        onClick(label = editLabel) {
            onStartEditing()
            true
        }
    } ?: Modifier.clickable(onClickLabel = editLabel, role = Role.Button, onClick = onStartEditing)
    Box(Modifier.fillMaxWidth().height(48.dp)) {
        Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(46.dp).clickable(role = Role.Button, onClick = onStartEditing),
                contentAlignment = Alignment.Center,
            ) { SecurityMark(security) }
            Box(
                Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clipToBounds()
                    .onSizeChanged { size -> width = max(1f, size.width.toFloat()) }
                    .then(middle),
                contentAlignment = Alignment.Center,
            ) {
                val reached = if (slide == null) 0f else (abs(slide.x) / (width * 0.55f)).coerceIn(0f, 1f)
                Row(
                    Modifier.graphicsLayer {
                        translationX = slide?.x ?: 0f
                        alpha = 1f - reached * 0.9f
                    },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (security == MobileSecurity.NOT_SECURE) {
                        Text(
                            stringResource(R.string.address_not_secure),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = MaterialTheme.colorScheme.error,
                            maxLines = 1,
                            modifier = Modifier.padding(end = 6.dp),
                        )
                    }
                    Text(
                        text = host.ifEmpty { stringResource(R.string.address_hint) },
                        fontSize = 15.5.sp,
                        fontWeight = if (host.isEmpty()) FontWeight.Normal else FontWeight.SemiBold,
                        color = when {
                            host.isEmpty() -> MaterialTheme.colorScheme.onSurfaceVariant
                            security == MobileSecurity.NOT_SECURE -> MaterialTheme.colorScheme.error
                            else -> MaterialTheme.colorScheme.onSurface
                        },
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (slide != null && slide.ghost.isNotEmpty()) {
                    Text(
                        text = slide.ghost,
                        fontSize = 15.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = if (slide.ghostIsNew) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.graphicsLayer {
                            translationX = slide.x + (if (slide.x < 0f) width else -width) * 0.78f
                            alpha = reached
                        },
                    )
                }
            }
            if (host.isNotEmpty()) {
                IconButton(onClick = onReloadOrStop, modifier = Modifier.size(46.dp)) {
                    Icon(
                        imageVector = if (loading) Icons.Filled.Close else Icons.Filled.Refresh,
                        contentDescription = stringResource(if (loading) R.string.browser_stop else R.string.browser_reload),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                Spacer(Modifier.size(46.dp))
            }
        }
        if (progress != null) {
            Box(
                Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth(progress.coerceIn(0, 100) / 100f)
                    .height(3.dp)
                    .background(MaterialTheme.colorScheme.primary),
            )
        }
    }
}

@Composable
private fun ClosedField(
    host: String,
    security: MobileSecurity,
    loading: Boolean,
    onStartEditing: () -> Unit,
    onReloadOrStop: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClickLabel = stringResource(R.string.address_edit), role = Role.Button, onClick = onStartEditing)
            .padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SecurityMark(security)
        if (security == MobileSecurity.NOT_SECURE) {
            Text(
                stringResource(R.string.address_not_secure),
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.error,
                maxLines = 1,
                modifier = Modifier.padding(start = 6.dp),
            )
        }
        Text(
            text = host.ifEmpty { stringResource(R.string.address_hint) },
            style = MaterialTheme.typography.bodyLarge,
            color = if (host.isEmpty()) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(horizontal = 8.dp),
        )
        if (host.isNotEmpty()) {
            IconButton(onClick = onReloadOrStop) {
                Icon(
                    imageVector = if (loading) Icons.Filled.Close else Icons.Filled.Refresh,
                    contentDescription = stringResource(if (loading) R.string.browser_stop else R.string.browser_reload),
                )
            }
        }
    }
}

@Composable
internal fun SecurityMark(security: MobileSecurity, size: Modifier = Modifier.size(18.dp)) {
    when (security) {
        MobileSecurity.SECURE -> Icon(
            Icons.Filled.Lock,
            contentDescription = stringResource(R.string.address_secure),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = size,
        )
        MobileSecurity.NOT_SECURE -> Icon(
            Icons.Filled.Warning,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.error,
            modifier = size,
        )
        MobileSecurity.NONE -> Icon(
            Icons.Filled.Search,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = size,
        )
    }
}

@Composable
private fun EditingField(
    field: TextFieldValue,
    onFieldChange: (TextFieldValue) -> Unit,
    onSubmit: (String) -> Unit,
    onStopEditing: () -> Unit,
) {
    val requester = remember { FocusRequester() }
    LaunchedEffect(Unit) { requester.requestFocus() }
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (field.text.isEmpty()) {
                Text(
                    stringResource(R.string.address_hint),
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
            BasicTextField(
                value = field,
                onValueChange = onFieldChange,
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { onSubmit(field.text) }),
                modifier = Modifier.fillMaxWidth().focusRequester(requester),
            )
        }
        if (field.text.isNotEmpty()) {
            IconButton(onClick = { onFieldChange(TextFieldValue("")) }) {
                Icon(Icons.Filled.Clear, contentDescription = stringResource(R.string.address_clear))
            }
        }
        TextButton(onClick = onStopEditing) { Text(stringResource(R.string.common_cancel)) }
    }
}
