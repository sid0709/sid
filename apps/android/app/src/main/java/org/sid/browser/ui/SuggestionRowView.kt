package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.SuggestionRow

/** [title] with the first place [query] appears in it (ignoring case) in heavier type: `mark` in the design. */
private fun highlighted(title: String, query: String): AnnotatedString {
    val at = if (query.isEmpty()) -1 else title.indexOf(query, ignoreCase = true)
    if (at < 0) return AnnotatedString(title)
    val end = at + query.length
    return buildAnnotatedString {
        append(title.substring(0, at))
        withStyle(SpanStyle(fontWeight = FontWeight(780))) { append(title.substring(at, end)) }
        append(title.substring(end))
    }
}

/**
 * One row of the list (`.sg`): a round icon, the [title] with what was typed in heavier type, a smaller line under it
 * and, when [onFill] is there, the arrow that copies the row's words into the address field. The [best] row has the
 * brand tint and keeps it while pressed; another row takes the pill colour while pressed. [description] is what a screen
 * reader says for the whole row, when the words on it are not enough.
 */
@Composable
internal fun SuggestionLine(
    icon: String,
    title: String,
    query: String,
    sub: String?,
    best: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    accent: Boolean = false,
    description: String? = null,
    onFill: (() -> Unit)? = null,
) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val shade = when {
        best -> sid.brand.copy(alpha = .11f)
        down -> sid.pill
        else -> Color.Transparent
    }
    val label = remember(title, query) { highlighted(title, query) }
    Row(modifier.fillMaxWidth().background(shade).padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier
                .weight(1f)
                .heightIn(min = 58.dp)
                .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
                .then(if (description != null) Modifier.semantics { contentDescription = description } else Modifier)
                .padding(start = 16.dp, top = 6.dp, end = 8.dp, bottom = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(36.dp).clip(CircleShape).background(sid.wash), contentAlignment = Alignment.Center) {
                SidIcon(icon, size = 19.dp, tint = if (accent) sid.accent else sid.muted)
            }
            Column(Modifier.weight(1f)) {
                SheetText(label, 15.5f, weight = 560)
                if (sub != null) SheetText(sub, 12.5f, color = sid.muted, maxLines = 1)
            }
        }
        if (onFill != null) {
            val fill = stringResource(R.string.sheets_suggest_fill)
            Box(
                Modifier.size(44.dp).sheetTap(onFill, shape = CircleShape).semantics { contentDescription = fill },
                contentAlignment = Alignment.Center,
            ) { SidIcon("fill", size = 18.dp, tint = sid.muted) }
        }
    }
}

/** The answer to a sum or a conversion (`.ans`): the sum, the answer big under it, and what a tap does. */
@Composable
internal fun AnswerCard(row: SuggestionRow.Answer, onClick: () -> Unit) {
    val shape = RoundedCornerShape(22.dp)
    val ring = if (sid.dark) Color.White.copy(alpha = .07f) else Color(14, 22, 36).copy(alpha = .06f)
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
            .shadow(12.dp, shape, clip = false)
            .border(1.dp, ring, shape)
            .clip(shape)
            .background(sid.card)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, role = Role.Button, onClick = onClick)
            .padding(start = 18.dp, top = 14.dp, end = 18.dp, bottom = 12.dp),
        verticalArrangement = Arrangement.spacedBy(1.dp),
    ) {
        SheetText(row.question, 13f, color = sid.muted, maxLines = 1)
        SheetText(row.result, 32f, weight = 720, lineHeight = 1.2f, spacing = -.025f, maxLines = 1, tabular = true)
        SheetText(stringResource(R.string.address_copy_answer), 12.5f, Modifier.padding(top = 4.dp), color = sid.accent, weight = 700)
    }
}
