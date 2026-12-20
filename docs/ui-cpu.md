# Sid's own interface and the CPU

The owner saw Sid take about 15% of a core in Activity Monitor (2026-12-16, 1.84.1). This plan
says where Sid's own interface spends the CPU and what changes, in four steps.

## Where it goes

Web pages are drawn by Chromium in its own processes (`SID Helper (Renderer)`, `SID Helper
(GPU)`), as in Chrome. Sid's interface is drawn by GPUI in the main process (`SID`). Rust is not
the cost. The cost is how often GPUI is asked for a frame, and how much each frame rebuilds.

- GPUI rebuilds a view's whole element tree, lays it out and paints it each time the view is
  drawn. A view that is drawn again also draws its ancestors again. A view that was not notified
  can be kept from the last frame (`AnyView::cached`), but Sid uses this nowhere.
- `BrowserWindow` draws the whole window as one view: tabs, toolbar, bars, agent panel, page area.
- Anything that turns (`with_animation(...).repeat()`) asks for a frame at every display refresh:
  120 a second on the built-in ProMotion screen. So one loading tab rebuilds the whole window 120
  times a second until the page has loaded. The same holds for the proxy check, an extension
  panel that opens and the model picker.
- Full Agent: while a mission works, the view asks for a frame at every refresh. When nothing works
  it is still drawn 30 times a second (`AMBIENT`), forever, for Sid's breath and the drift of the
  ground. Each frame rebuilds the whole Full Agent view and builds the board's strokes again: every
  trace and up to 72 segments of the ring are tessellated on the CPU.

Measured 2026-12-16 on 1.84.1 with nothing turning (no page loading, Full Agent not shown): `SID`
3.2%, the renderer 1.6%. The main thread waited in 1,496 of 1,544 samples. That is the floor of an
idle window (CEF's pump 30 times a second and the window's tick). It is not in this plan.

## The steps

### 1. Fewer frames (small)

- Things that turn do it in steps, 30 a second, on a timer, instead of at every display refresh.
  A short ring looks the same. One helper does it for every spinner in Sid.
- Full Agent stands still when nothing works and no note is up: no breath, no drift, the ring
  still. While a mission works it moves 30 times a second. Panels that slide still slide at the
  display's rate (a fifth of a second).
- A note's end is one timer at its end, not a frame every 33 ms until then.

### 2. The board's strokes are kept (small)

- The traces are built once for the board's room and the traces' look, and painted from that
  until either changes. The dots that flow along them are quads, as now.
- The ring is built once as 72 segments for the room. Turning it changes which segment has which
  colour, so a frame builds nothing new. The ring turns in steps of 5°.

### 3. The site's icon while a tab loads (small)

Chrome shows the site's icon while the page loads, with the loading ring round it. Sid showed only
the ring, until the page had loaded, even when it had the icon.

- While a tab loads and Sid has its site's icon, the tab shows the icon with the ring round it.
  Without an icon, it shows the ring alone, as now.
- An icon the page sends during the load shows at once.
- The window remembers the icons of the sites it has shown (up to 200). A tab that opens a site
  the window has shown has its icon from the start.

### 4. The window is kept between frames (large)

- `BrowserWindow`'s browser view is drawn inside one cached part. The part is drawn again when
  `BrowserWindow` is notified, when the window's size changes and on GPUI's refreshes (hover). Any
  other frame keeps the last one: GPUI replays its layout, hitboxes, listeners, key bindings,
  input handlers and deferred popups.
- The rings that turn in the window (a loading tab, the proxy check, an extension panel opening,
  the model picker) are no longer drawn by the part. Where one goes, the part leaves a place. A
  small motion layer over the part draws the rings at those places, clipped as the place was. Only
  the layer is drawn 30 times a second, with the window's root, which is a thin shell now.
  Popups still draw over the rings.
- Full Agent the same way: the today rail, the missions panel, the top bar and the conversation
  are cached parts. The ground and the board are drawn by a part that the animation notifies, so
  a frame of the board does not rebuild the conversation.

Notes for step 4:

- A cached part observes its owner, so every change the owner is told of draws it again. Nothing
  is cached past a change the owner was notified of.
- What a part records while it is drawn (where the tabs are for a drag, where a popup's button
  is) stays valid while the part is kept, because the part keeps its bounds. It is cleared when
  the part is drawn again, as before.
- A notify from inside a draw schedules no frame in GPUI. Such a change shows with the next real
  change, as before.

## What to expect

These are estimates. They assume the 15% was `SID` while something turned (a loading tab or the
Full Agent board). They are not measured: Sid is not driven to test, and the owner checks by hand.

| Case | Before | After step 1 | After all four |
| --- | --- | --- | --- |
| A tab loading | Whole window rebuilt 120×/s: about 12% over the floor | Whole window 30×/s: about 3% | Motion layer only, 30×/s: under 0.5% |
| Full Agent, nothing working | Whole view 30×/s with the ring rebuilt: about 8–12% | Still: 0% | 0% |
| Full Agent, a mission working | Whole view 120×/s with the strokes rebuilt: 12–20% | 30×/s: about 4% | Board and ground only, strokes kept: about 1% |

So the 15% case should come to about 3–4% for `SID`, most of it the idle floor. WindowServer, which
composes every frame Sid presents, also does less. Pages' own work (a video, a page's scripts) is
Chromium's and does not change.

## Checks

- Unit tests: the step helper (30 a second, one timer per view), the ring's segment colours, the
  path cache's keys, the icon kept per site and its cap, and that the cached part is drawn again
  when its owner is notified.
- The owner checks by hand in Activity Monitor: a loading tab, Full Agent idle and working, tab
  drag, toolbar menus, the address bar, hovering tabs.

## Status

Built on 2026-12-16, on `feat/helpmesid-domain`, not pushed. Not yet checked in the running app.

| Step | Version | What |
| --- | --- | --- |
| 1 | 1.84.2 | `agent_home::frame`: rings turn 30 times a second on a timer |
| 1, 2 | 1.84.3 | Full Agent still with nothing at work (`home/motion.rs`); board strokes kept (`paint/strokes.rs`) |
| 3 | 1.85.0 | Site icon with an arc while a tab loads; icons kept per site (`window/favicons.rs`) |
| 4 | 1.85.1 | `agent_home::part::Part`; the browser view cached, rings on the motion layer (`chrome/rings.rs`) |
| 4 | 1.85.2 | Full Agent: backdrop (ground, board, Sid) behind a cached content part; a minute beat for "how long ago" |

Two things learned on the way:

- A part made while a frame is drawn is never drawn again for its owner: GPUI records a cached view for
  invalidation only when its own drawing is the first thing in the frame to touch it. Parts are made with their
  owner (`BrowserWindow::new`, `AgentHome::new`).
- With nothing drawn while nothing moves, text that tells time ("5 min ago") no longer refreshed itself through
  the idle frames. Full Agent draws its content again once a minute for it.

## Update 2026-12-18 (1.130.0): Full Agent no longer moves

Full Agent was drawn again as the Astryx canvas draws it (`docs/full-agent-harness.md` §13). Nothing in
it turns, drifts, flows or slides now: its ring and its wires stand still. So the pieces above that
served the board are gone: the backdrop part, the content part, the board's strokes (`paint/strokes.rs`),
the sliding panels and Calm. The view is drawn when something changes, when a note's time is over and
once a minute for "how long ago" (`home/motion.rs`). A mission at work costs Full Agent no frames of its
own. Not yet checked in the running app.
