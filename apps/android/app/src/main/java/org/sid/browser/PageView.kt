package org.sid.browser

import android.webkit.WebView
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import java.util.concurrent.atomic.AtomicInteger

/** A tab's web view with what the app keeps beside it. Created once per tab, kept until the tab closes. */
internal class PageView(
    val tabId: ULong,
    val isPrivate: Boolean,
    val webView: WebView,
    /** What the screen shows: the web view inside a pull-to-refresh layout. */
    val container: SwipeRefreshLayout,
) {
    /** The address of the page in front. Read on the thread that decides on blocking, so volatile. */
    @Volatile
    var pageUrl: String = ""

    /** Requests stopped on the page now showing. */
    val blocked = AtomicInteger(0)

    /** The address an error page stands in for; such a page is not a visit. */
    var errorAddress: String? = null

    /** The address the latest load of the page's main frame started with. */
    var started: String = ""

    /** The page was asked for as a computer's page. */
    var desktop: Boolean = false

    /** The HTTPS address the page was last sent to in place of an HTTP one; the same one is not tried twice in a row. */
    var lastUpgrade: String? = null

    /** The address of the visit recorded for the page now showing, so a late title can be added to it. */
    var visit: String? = null

    /** The title the recorded visit has. */
    var visitTitle: String = ""

    /** The web view was destroyed (the tab closed or the process of the page ended). */
    var destroyed: Boolean = false
}
