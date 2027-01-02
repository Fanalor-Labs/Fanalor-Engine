// Pointer lock from a tick, in the browser: the mouse-look example built
// for the web; no lock before any click, a click and the canvas is the
// page's pointer-lock element — and the game reads Locked; the page lets go
// behind the game's back and the game reads None while still asking; a
// click locks again. On WebGPU and WebGL2.
//
//   node crates/fanalor-player/web/test/pointerlock.mjs [--skip-build] [--out DIR]
//
// What it pins (docs/decisions/151-mouse-look-is-a-rate-beside-the-stick-and-a.md):
// `tick.window.set_cursor_grab(Locked)` reaches the canvas's
// `requestPointerLock` through winit at the end of a frame with a gesture,
// and the loop reads the page's `pointerLockElement` every frame, so a
// release the browser makes on its own reaches `tick.window.cursor_grab()`.
// Headless Chromium does not let go on a synthetic Escape (its key goes to
// the page, not to the browser's own handling), so the page lets go through
// `document.exitPointerLock()` — the same `pointerlockchange` the browser's
// Escape makes.
//
// Builds into DIR (default: target/web-pointerlock). See harness.mjs for
// what it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-pointerlock");
const site = build({ out, manifest: "mouse_look.build.ron", skipBuild });

// The floor of scenes/shapes3d.ron, which the example looks at.
const colours = { floor: encode([0.35, 0.37, 0.4]) };

const lockElement = (page) => page.evaluate(() => document.pointerLockElement?.tagName ?? null);

// Patient: on a software adapter with the machine busy, the game's next
// tick — what reads the lock back — came 11 s after the click (stage 196).
async function until(read, wanted, timeout = 30_000) {
  const deadline = Date.now() + timeout;
  let now = await read();
  while (now !== wanted && Date.now() < deadline) {
    await new Promise((later) => setTimeout(later, 100));
    now = await read();
  }
  return now;
}

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "pointerlock",
    check: async (page) => {
      const lines = [];
      page.on("console", (message) => lines.push(message.text()));
      // What the game last logged it reads of the cursor.
      const gameReads = async () => {
        const said = lines.filter((line) => line.includes("cursor grab: ")).at(-1);
        return said?.match(/cursor grab: (\w+)/)?.[1] ?? "None";
      };

      const first = await waitFor(page, colours, (f) => f.floor.count > 20_000);
      if (!first.ok) return `the scene was not drawn: ${JSON.stringify(first.found)}`;
      await page.waitForTimeout(500);
      if ((await lockElement(page)) !== null) return "the pointer was locked before any click";

      await page.mouse.click(480, 270);
      const locked = await until(() => lockElement(page), "CANVAS");
      const read = await until(gameReads, "Locked");
      console.log(`after the click: pointer-lock element ${locked}, the game reads ${read}`);
      if (locked !== "CANVAS") return "the canvas was not locked after the click";
      if (read !== "Locked") return "the game did not read the lock back";

      // The page lets go behind the game's back, as the browser's Escape does.
      await page.evaluate(() => document.exitPointerLock());
      const released = await until(() => lockElement(page), null);
      const readReleased = await until(gameReads, "None");
      const reported = lines.some((line) => line.includes("let go of the pointer lock"));
      console.log(
        `after the page let go: element ${released}, the game reads ${readReleased}, ` +
          `the loop said so: ${reported}`,
      );
      if (released !== null) return "the page did not let go";
      if (readReleased !== "None") return "the release did not reach the game";
      if (!reported) return "the loop did not report the release";
      if (!lines.some((line) => line.includes("cursor grab: None (asked for Locked)"))) {
        return "the game no longer asked for the lock after the page let go";
      }

      // Still asked for: the next click locks again.
      await page.waitForTimeout(300);
      await page.mouse.click(480, 270);
      const again = await until(() => lockElement(page), "CANVAS");
      console.log(`after a second click: pointer-lock element ${again}`);
      if (again !== "CANVAS") return "the second click did not lock again";
      return null;
    },
  });
} finally {
  server.close();
}
