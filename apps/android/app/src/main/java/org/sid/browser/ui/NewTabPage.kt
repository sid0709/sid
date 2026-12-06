@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalFoundationApi::class)

package org.sid.browser.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Bookmarks
import androidx.compose.material.icons.filled.FileDownload
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.displayHost

/** Most tiles on the page. */
private const val MOST_SITES = 8

/** A screen at least this wide (in dp) is "wide". */
private const val WIDE_WIDTH_DP = 600

/** One of the four quick links: an icon, the string resource of its label, and what it does. */
private class NewTabQuickLink(val icon: ImageVector, val label: Int, val onClick: () -> Unit)

/**
 * The page a new tab shows: the Sid name, a search box that opens the address editor, the most visited sites as
 * tiles (a long press offers to remove one), and quick links. A private tab shows what private browsing does
 * instead of the tiles.
 */
@Composable
internal fun NewTabPage(
    sites: List<MobileSite>,
    privateMode: Boolean,
    onSearch: () -> Unit,
    onOpenSite: (MobileSite) -> Unit,
    onRemoveSite: (MobileSite) -> Unit,
    onOpenBookmarks: () -> Unit,
    onOpenHistory: () -> Unit,
    onOpenReadingList: () -> Unit,
    onOpenDownloads: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val wide = LocalConfiguration.current.screenWidthDp >= WIDE_WIDTH_DP
    val links = listOf(
        NewTabQuickLink(Icons.Filled.Bookmarks, R.string.newtab_bookmarks, onOpenBookmarks),
        NewTabQuickLink(Icons.Filled.History, R.string.newtab_history, onOpenHistory),
        NewTabQuickLink(Icons.AutoMirrored.Filled.List, R.string.newtab_reading_list, onOpenReadingList),
        NewTabQuickLink(Icons.Filled.FileDownload, R.string.newtab_downloads, onOpenDownloads),
    )

    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                modifier = Modifier.widthIn(max = 640.dp).fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.displaySmall,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier
                        .padding(top = 16.dp, bottom = 24.dp)
                        .semantics { heading() },
                )
                SearchBox(onSearch = onSearch)
                Spacer(modifier = Modifier.height(24.dp))
                if (privateMode) {
                    PrivateCard()
                } else if (sites.isNotEmpty()) {
                    TopSites(
                        sites = sites.take(MOST_SITES),
                        columns = if (wide) 8 else 4,
                        onOpen = onOpenSite,
                        onRemove = onRemoveSite,
                    )
                }
                Spacer(modifier = Modifier.height(24.dp))
                QuickLinks(links = links, perRow = if (wide) 4 else 2)
            }
        }
    }
}

/** Looks like a search field but is one button: it hands the typing to the address bar. */
@Composable
private fun SearchBox(onSearch: () -> Unit) {
    Surface(
        onClick = onSearch,
        modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp),
        shape = RoundedCornerShape(28.dp),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 18.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = Icons.Filled.Search,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = stringResource(R.string.newtab_search_hint),
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** The tiles in rows of [columns]; a short last row keeps the tile size by leaving room for the missing ones. */
@Composable
private fun TopSites(
    sites: List<MobileSite>,
    columns: Int,
    onOpen: (MobileSite) -> Unit,
    onRemove: (MobileSite) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        sites.chunked(columns).forEach { rowSites ->
            Row(modifier = Modifier.fillMaxWidth()) {
                rowSites.forEach { site ->
                    key(site.address) {
                        SiteTile(
                            site = site,
                            onOpen = { onOpen(site) },
                            onRemove = { onRemove(site) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                repeat(columns - rowSites.size) { Spacer(modifier = Modifier.weight(1f)) }
            }
        }
    }
}

/** One site: a round tile with its first letter, and its name under it. A long press opens a Remove menu. */
@Composable
private fun SiteTile(
    site: MobileSite,
    onOpen: () -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val host = remember(site.address) { displayHost(site.address) }
    val label = site.title.ifEmpty { host.ifEmpty { site.address } }
    val tone = tileTone(host.ifEmpty { label })

    Box(modifier = modifier) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(RoundedCornerShape(12.dp))
                .combinedClickable(
                    onLongClickLabel = stringResource(R.string.newtab_site_options),
                    onLongClick = { menuOpen = true },
                    onClick = onOpen,
                )
                .padding(horizontal = 4.dp, vertical = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(tone.container)
                    .clearAndSetSemantics { },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = firstLetterOf(label),
                    style = MaterialTheme.typography.titleLarge,
                    color = tone.content,
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
            )
        }
        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.common_remove)) },
                onClick = {
                    menuOpen = false
                    onRemove()
                },
            )
        }
    }
}

/** A tile's colours. */
private class NewTabTileTone(val container: Color, val content: Color)

/** One of four tonal pairs, always the same one for the same text. */
@Composable
private fun tileTone(seed: String): NewTabTileTone {
    val scheme = MaterialTheme.colorScheme
    return when ((seed.hashCode() and Int.MAX_VALUE) % 4) {
        0 -> NewTabTileTone(scheme.primaryContainer, scheme.onPrimaryContainer)
        1 -> NewTabTileTone(scheme.secondaryContainer, scheme.onSecondaryContainer)
        2 -> NewTabTileTone(scheme.tertiaryContainer, scheme.onTertiaryContainer)
        else -> NewTabTileTone(scheme.surfaceVariant, scheme.onSurfaceVariant)
    }
}

/** The first letter or digit of a text, upper case; empty when it has none. */
private fun firstLetterOf(text: String): String {
    val letter = text.firstOrNull { it.isLetterOrDigit() } ?: return ""
    return letter.uppercaseChar().toString()
}

/** What private browsing does, in place of the tiles. */
@Composable
private fun PrivateCard() {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = stringResource(R.string.newtab_private_title),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.semantics { heading() },
            )
            PrivateLine(icon = Icons.Filled.VisibilityOff, text = R.string.newtab_private_not_saved)
            PrivateLine(icon = Icons.Filled.FileDownload, text = R.string.newtab_private_kept)
            PrivateLine(icon = Icons.Filled.Visibility, text = R.string.newtab_private_visible)
        }
    }
}

@Composable
private fun PrivateLine(icon: ImageVector, text: Int) {
    Row(verticalAlignment = Alignment.Top) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(24.dp),
        )
        Spacer(modifier = Modifier.width(12.dp))
        Text(
            text = stringResource(text),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.weight(1f),
        )
    }
}

/** The quick links in rows of [perRow] equal cards. */
@Composable
private fun QuickLinks(links: List<NewTabQuickLink>, perRow: Int) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        links.chunked(perRow).forEach { rowLinks ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                rowLinks.forEach { link -> QuickLinkCard(link = link, modifier = Modifier.weight(1f)) }
                repeat(perRow - rowLinks.size) { Spacer(modifier = Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun QuickLinkCard(link: NewTabQuickLink, modifier: Modifier = Modifier) {
    Surface(
        onClick = link.onClick,
        modifier = modifier.heightIn(min = 56.dp),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = link.icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
            )
            Spacer(modifier = Modifier.width(12.dp))
            Text(
                text = stringResource(link.label),
                style = MaterialTheme.typography.titleSmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
