@file:OptIn(ExperimentalFoundationApi::class)

package org.sid.browser.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R
import org.sid.browser.agent.SidMark
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.displayHost

/** How many tiles stand in a row. */
private const val GRID_COLUMNS = 4

/**
 * The page a new tab shows, as the design's `ntpPage` draws it: the Sid name, a search pill that opens the address
 * editor, the most visited sites as tiles with the bookmarks as the last one (a long press on a site offers to remove
 * it), then a card with the gesture tip, the reading list and a card with what the blocker did. A private tab shows
 * what private browsing does instead.
 */
@Composable
internal fun NewTabPage(
    sites: List<MobileSite>,
    readingList: List<MobileSite>,
    blocked: Int,
    privateMode: Boolean,
    tipHidden: Boolean,
    onHideTip: () -> Unit,
    onSearch: () -> Unit,
    onOpenSite: (MobileSite) -> Unit,
    onRemoveSite: (MobileSite) -> Unit,
    onOpenBookmarks: () -> Unit,
    onOpenReadingList: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(modifier.fillMaxSize().background(sid.bg)) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 30.dp, bottom = 14.dp),
                verticalArrangement = Arrangement.spacedBy(26.dp),
            ) {
                if (privateMode) {
                    PrivateNotes(Modifier.padding(horizontal = 18.dp))
                } else {
                    val side = Modifier.padding(horizontal = 18.dp)
                    Brand(side)
                    SearchPill(onSearch, side)
                    SiteGrid(sites, onOpenSite, onRemoveSite, onOpenBookmarks, side)
                    if (!tipHidden) {
                        NtpCard(
                            icon = "hand",
                            title = stringResource(R.string.newtab_tip_title),
                            body = stringResource(R.string.newtab_tip_body),
                            modifier = side,
                            onClose = onHideTip,
                        )
                    }
                    if (readingList.isNotEmpty()) ReadingList(readingList, onOpenSite, onOpenReadingList)
                    NtpCard(
                        icon = "shield",
                        title = pluralStringResource(R.plurals.newtab_blocked_title, blocked, blocked),
                        body = stringResource(R.string.newtab_blocked_body),
                        modifier = side,
                    )
                }
            }
        }
    }
}

/** The Sid mark and name (`.ntp-brand`). */
@Composable
private fun Brand(modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().padding(top = 6.dp).semantics(mergeDescendants = true) { heading() },
        horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidMark(width = 30.dp, tint = sid.brand)
        ChromeText(stringResource(R.string.app_name), 32f, weight = 790, spacing = -0.035f)
    }
}

/** Looks like a search field but is one button: it hands the typing to the address bar (`.ntp-search`). */
@Composable
private fun SearchPill(onSearch: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier
            .fillMaxWidth()
            .height(54.dp)
            .clip(CircleShape)
            .background(sid.wash)
            .border(1.dp, sid.line, CircleShape)
            .chromeClickable(onClick = onSearch)
            .padding(horizontal = 20.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon("search", size = 21.dp, tint = sid.muted)
        ChromeText(stringResource(R.string.newtab_search_hint), 16.5f, color = sid.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** The sites in rows of four (`.ntp-grid`), then the bookmarks tile; a short last row keeps the tile width. */
@Composable
private fun SiteGrid(
    sites: List<MobileSite>,
    onOpen: (MobileSite) -> Unit,
    onRemove: (MobileSite) -> Unit,
    onBookmarks: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        (0..sites.size).chunked(GRID_COLUMNS).forEach { cells ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                cells.forEach { index ->
                    val site = sites.getOrNull(index)
                    if (site != null) {
                        key(site.address) {
                            SiteTile(site, onOpen = { onOpen(site) }, onRemove = { onRemove(site) }, modifier = Modifier.weight(1f))
                        }
                    } else {
                        BookmarksTile(onBookmarks, Modifier.weight(1f))
                    }
                }
                repeat(GRID_COLUMNS - cells.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** One site: its tile and its name under it (`.ntp-site`). A long press opens a Remove menu. */
@Composable
private fun SiteTile(site: MobileSite, onOpen: () -> Unit, onRemove: () -> Unit, modifier: Modifier = Modifier) {
    var menuOpen by remember { mutableStateOf(false) }
    val host = remember(site.address) { displayHost(site.address) }
    val label = site.title.ifEmpty { host.ifEmpty { site.address } }
    Box(modifier) {
        Column(
            Modifier
                .fillMaxWidth()
                .combinedClickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    role = Role.Button,
                    onLongClickLabel = stringResource(R.string.newtab_site_options),
                    onLongClick = { menuOpen = true },
                    onClick = onOpen,
                ),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SiteFav(
                host = host.ifEmpty { site.address },
                label = label,
                modifier = Modifier.clearAndSetSemantics { },
                size = 58.dp,
                radius = 19.dp,
                fontSize = 23.sp,
            )
            TileLabel(label)
        }
        ChromePopover(expanded = menuOpen, onDismiss = { menuOpen = false }) {
            ChromeMenuItem(
                label = stringResource(R.string.common_remove),
                onClick = {
                    menuOpen = false
                    onRemove()
                },
                icon = "trash",
            )
        }
    }
}

/** The bookmarks tile that ends the grid: the same size as a site's, in the wash colour with an accent bookmark. */
@Composable
private fun BookmarksTile(onClick: () -> Unit, modifier: Modifier = Modifier) {
    val label = stringResource(R.string.newtab_bookmarks)
    Column(
        modifier.fillMaxWidth().chromeClickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier.size(58.dp).clip(RoundedCornerShape(19.dp)).background(sid.wash).clearAndSetSemantics { },
            contentAlignment = Alignment.Center,
        ) { SidIcon("bm", tint = sid.accent) }
        TileLabel(label)
    }
}

@Composable
private fun TileLabel(label: String) {
    ChromeText(
        text = label,
        size = 12f,
        modifier = Modifier.fillMaxWidth(),
        weight = 620,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        align = TextAlign.Center,
    )
}
