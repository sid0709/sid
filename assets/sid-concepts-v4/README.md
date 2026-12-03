# Sid · Round 4 · Glass & White themes

Open `index.html` (hub). Each theme is one self-contained HTML file and works offline, with fonts, photos and the 8 Sid videos embedded:

| Theme | File | Mood |
|---|---|---|
| Idea Flow | `flow.html` | Orders become streams from Sid → result; glass nodes slide along 5 stations |
| Smart Clean | `clean.html` | Apple-white widget dashboard, one blue accent |
| Box | `box.html` | Missions as 3D frosted glass boxes on a shelf; lid opens for options, sealed when done |
| Memory Cloud | `cloud.html` | Glass orbs in a soft cloud; memories light up while Sid thinks |

Deep links: `#scene=hero`, `#scene=chat`, `#scene=order`, `#scene=overview`, `#scene=expand` (`&m=dinner&step=2`).

Sid's video state for each moment: first load → Intro (muted unless Sound is on) → Idle; mic or you talking → Listening; analyze → Thinking; running → Working; options → Presenting-Options; complete → Done; Humor toggle → Humor.

## Background removal
`_build/matte.py` mattes every frame:
1. Background-colour distance against the flat beige.
2. Closing, so the cream bib is protected.
3. Flood fill from the frame edges, so only background connected to the outside is removed.
4. Small enclosed pure-beige pockets are removed too (for example the hole inside the hair loop).
5. Soft 3 px fur band, then a beige despill on semi-transparent edge pixels.

`_build/make_videos.py` writes 480 px side-by-side colour|alpha H.264 MP4s. Pages composite them in WebGL (with a 2D-canvas fallback), so transparency works in Safari and in Chrome. The floor shadow is dropped and replaced by a CSS contact shadow.

Rebuild: `python _build/make_videos.py && python _build/build.py && python _build/hub.py` (numpy, scipy, Pillow, ffmpeg). Screenshots: `_build/shot.py`. Interaction test: `_build/itest.py`.
