# Sid browser context menus

On macOS, right-clicking opens an AppKit menu at the pointer. AppKit supplies the material, hover highlight, keyboard navigation, and screen-edge placement. Each row below lists the menu groups from top to bottom. A slash separates groups with a divider.

| Right-click location | Menu groups |
| --- | --- |
| Tab, in the horizontal strip or vertical rail | New Tab to the Right, Add Tab to New Split View (shows the tab together with the page in front, which stays in front on the left; with the page in front itself, or when either is pinned or in a split view already, it opens a new tab beside this one at once, with nothing to pick; Separate Split View and Swap Split View Sides when the tab is in one; two picked tabs have Add Tabs to New Split View), Add Tab to New Group, Move Tab to New Window, Move to Workspace › / Reload `⌘R`, Duplicate, Pin or Unpin, Mute Tab, Mute Site / Add Tab to Reading List / Show Tabs Vertically or Horizontally / Close `⌘W`, Close Other Tabs, Close Tabs to the Right, Reopen Closed Tab `⇧⌘T` |
| Empty space in the tab strip or rail | New Tab `⌘T`, Reopen Closed Tab `⇧⌘T`, Search Tabs... `⇧⌘A` / Bookmark All Tabs... `⇧⌘D`, Hide or Show Bookmarks Bar `⇧⌘B`, Name Window... / Show Tabs Vertically or Horizontally / Task Manager `⇧⎋` |
| Bookmark page, in the bar or inside a folder | Open in New Tab, Open in New Window, Open in Split View, Open in Incognito Window / Edit... / Cut, Copy, Paste / Delete / Add Page..., Add Folder... / Open bookmarks manager, Show Bookmark Bar › |
| Bookmark folder | Open All (N), Open All (N) in New Window, Open All (N) in Incognito Window, Open All (N) in New Tab Group / Rename... / Cut, Copy, Paste / Delete / Add Page..., Add Folder... / Open bookmarks manager, Show Bookmark Bar › |
| Empty space in the bookmarks bar | Same groups as a folder, with the count for the entire bar. Rename, Cut, Copy, and Delete are disabled. Paste accepts a saved bookmark or an address. |
| Address pill, not editing | Copy Link, Copy Clean Link, Create QR Code for This Page..., Edit Address / Always Show Full URLs |
| Address pill, while editing | Cut, Copy, Paste, Paste and Go, Select All / Always Show Full URLs |
| Web page background | Back, Forward, Reload `⌘R` / Ask the Agent About This Page / Save As..., Print... `⌘P`, Open in Reading Mode / Create QR Code for This Page... / Translate to Korean / View Page Source `⌘U`, Inspect |
| Sid Start Page background | New Tab, Customize Start Page, Bookmarks |

Move to Workspace lists the current browser workspaces. Show Bookmark Bar offers Always, On Start Page, and Never. Links and editable or selected text prepend their applicable link and editing groups to the web page menu. Unavailable navigation and reopening commands dim based on the current tab and session. A tab in a group also has a Tab Group submenu: Color, Rename Group..., Close Group, Save and Close Group, and Ungroup.

Tab moves carry the live Chromium page to the new window. Split pairs and window names are included in the session, and site muting is shared across windows in the same profile. Incognito windows use in-memory Chromium storage.

The split view button stands before the address (Settings > Appearance > Split view turns it off). A press splits the page with a new tab beside it at once, as the browser menu's Open in split view does (the tab menu's Add Tab to New Split View on a tab other than the page in front shows that tab beside the page instead). While the page is in a split view the button is drawn in the accent with a line under it, and a press opens a menu of Separate Split View and Swap Split View Sides.

Bookmark editing accepts a name and address. Cut and Copy preserve bookmark details on the clipboard. Page bookmarks can be pasted into a folder. Bookmark folders live on the bar.

Save As uses Chromium’s download flow. Reading mode processes the page locally. Inspect opens Chromium DevTools at the click location. Task Manager displays Chromium’s task list, CPU use, and memory use. QR code generation uses the Rust qrcode crate on every OS.
