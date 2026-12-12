// The courtyard (games/courtyard) played by a finger in a browser: its
// web build, as `cargo xtask dist --web` ships it, opened on a touch
// screen on WebGPU and on WebGL2. A thumb on the stick — the bottom-left
// corner, `Touch(BottomLeft, Up)` in its default.input.ron — slid up past
// the stick's radius (540 / 12 = 45 pixels) and held walks the player
// forward, away from the camera, into the first gem 2 m ahead: the game
// logs "courtyard: gem taken". Then a finger on the tag button low in the
// right half, `Touch(Area(left: 75, top: 55, width: 20, height: 35),
// Hold)` — 720..912 × 297..486 on this 960 × 540 page — tags: alone, the
// tag misses, and the game logs that (stage 171).
//
//   node crates/fanalor-player/web/test/courtyard-touch.mjs [--skip-build] [--out DIR]
//
// The fingers are Chromium's own touch input (DevTools'
// Input.dispatchTouchEvent), which reaches the canvas as pointer events of
// type "touch", as a phone's does. Builds into DIR (default:
// target/web-courtyard, courtyard.mjs's build, which CI reuses with
// --skip-build). See harness.mjs for what it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-courtyard");
const site = build({ out, manifest: "games/courtyard/build.ron", skipBuild });

/// What the game logs when its player takes a gem (`src/gems.rs`), and
/// when a tag of the player alone misses (`src/tag.rs`).
const GEM_TAKEN = "courtyard: gem taken";
const TAG_MISSES = /courtyard: .*'s tag \d+ misses/;
/// How long, at most, the thumb holds the stick, and the finger waits for
/// its tag: SwiftShader draws a few frames a second, and the game's steps
/// keep to the frames.
const WALK_MS = 30_000;
const TAG_MS = 15_000;

// The minimap's clear colour ringing the yard (courtyard.mjs): the game is
// running once it is on screen.
const colours = { border: [71, 78, 90] };

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "courtyard-touch",
    pageOptions: { hasTouch: true, isMobile: false },
    check: async (page, _backend, consoleLines) => {
      const first = await waitFor(page, colours, (f) => f.border.count > 5_000);
      if (!first.ok) return `the courtyard was not drawn: ${JSON.stringify(first.found)}`;
      if (consoleLines.some((line) => line.includes(GEM_TAKEN))) {
        return "a gem was taken before the thumb walked";
      }

      const cdp = await page.context().newCDPSession(page);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points });
      const said = async (match, ms) => {
        const deadline = Date.now() + ms;
        while (Date.now() < deadline) {
          if (consoleLines.some((line) => match(line))) return true;
          await page.waitForTimeout(100);
        }
        return consoleLines.some((line) => match(line));
      };

      // A thumb down in the stick's corner, slid up 60 pixels, held —
      // moved a pixel now and then to keep the finger alive — until the
      // gem is taken.
      const thumb = { x: 150, y: 440, id: 1 };
      await touch("touchStart", [thumb]);
      for (let y = 440; y >= 380; y -= 10) {
        await touch("touchMove", [{ ...thumb, y }]);
        await page.waitForTimeout(20);
      }
      const walkStart = Date.now();
      let taken = false;
      for (let i = 0; Date.now() - walkStart < WALK_MS; i++) {
        if (consoleLines.some((line) => line.includes(GEM_TAKEN))) {
          taken = true;
          break;
        }
        await touch("touchMove", [{ ...thumb, y: 380 - (i % 2) }]);
        await page.waitForTimeout(100);
      }
      await touch("touchEnd", []);
      console.log(`walked into the gem in ${Date.now() - walkStart} ms: ${taken}`);
      if (!taken) return `the thumb did not walk the player into the gem in ${WALK_MS} ms`;

      // A finger on the tag button, held a moment, lifted.
      await page.waitForTimeout(500);
      await touch("touchStart", [{ x: 816, y: 391, id: 2 }]);
      const tagged = await said((line) => TAG_MISSES.test(line), TAG_MS);
      await touch("touchEnd", []);
      if (!tagged) return `the tag button did not tag in ${TAG_MS} ms`;
      return null;
    },
  });
} finally {
  server.close();
}
