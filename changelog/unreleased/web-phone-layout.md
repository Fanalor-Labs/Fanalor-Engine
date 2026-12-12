### Fixed
- **The site's game pages fit a phone.** The game's box had a 240px
  minimum height, which its 16:9 shape turned into a 427px minimum width:
  wider than a 360px phone in portrait, cutting off its right side
  (courtyard's minimap, breakout's right wall). In landscape nothing held
  it under the screen's height, so the sticky header covered its top. The
  box is now never wider than its column nor taller than the visible
  screen (`svh`, `vh` where there is none) less the header, whose height
  `site.js` measures since it wraps on a phone; held by the height, it
  stays 16:9 and centred, and never narrower than 320px or its column. A
  Fullscreen button under each box (Fullscreen API, with Safari's
  `webkit` names) puts the game on the screen with an exit button inside;
  it is hidden where the browser has no element fullscreen, as on an
  iPhone. Fullscreen asks a phone for landscape
  (`screen.orientation.lock`), as a video player does, keeps it through
  the game's own fullscreen, and lets it go on the way out.
  `website/test/phone.mjs` checks the four pages in both languages at
  360×780 and 780×360, rotated and in fullscreen, and a 1280×200 window,
  on every pull request.
