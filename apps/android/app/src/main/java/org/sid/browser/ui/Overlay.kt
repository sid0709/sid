package org.sid.browser.ui

/** What is drawn over the browser, full screen. */
internal enum class Overlay {
    None, Tabs, Bookmarks, History, ReadingList, Downloads, Settings, RemoteTabs, AccountInbox;

    /** One of the four lists of the library, which the library's tab bar switches between. */
    val isLibrary: Boolean get() = this == Bookmarks || this == History || this == ReadingList || this == Downloads
}
