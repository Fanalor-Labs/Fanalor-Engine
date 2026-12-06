// 2.5D in the browser: `cargo xtask dist --web` of sprites3d.build.ron,
// opened on WebGPU and on WebGL2 — a ring sprite cut out of its texture's
// alpha, turned to the camera; a 2D camera's render texture, a red square
// on green, on a 3D screen, drawn before the 3D camera that shows it; a
// HUD tag kept over the coin sprite's projected place. All unlit through
// no tone curve, so each reads back in its own colour. What the native
// headless frame draws (crates/fanalor-core/tests/sprites3d_scene.rs):
// the ring ~7 300 pixels round (294, 249) — a filled square would be
// ~15 000 — the red square ~1 000 round (480, 211), the tag 120 × 24 round
// (666, 198).
//
//   node crates/fanalor-player/web/test/sprites3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-sprites3d). See harness.mjs for what
// it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-sprites3d");
const site = build({ out, manifest: "sprites3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  ring: encode([1.0, 0.5, 0.0]),
  red: encode([1.0, 0.0, 0.0]),
  green: encode([0.1, 0.8, 0.1]),
  tag: encode([0.2, 0.9, 1.0]),
  // A texture or mesh that did not load.
  magenta: [255, 0, 255],
};
const near = (a, b, by) => Math.abs(a - b) <= by;
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "sprites3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.ring.count > 6_000 && f.ring.count < 9_000
          && near(f.ring.x, 294, 4) && near(f.ring.y, 249, 4)
          && f.red.count > 800 && near(f.red.x, 480, 3) && near(f.red.y, 211, 3)
          && f.green.count > 10 * f.red.count
          && f.tag.count > 2_600 && near(f.tag.x, 666, 2) && near(f.tag.y, 198, 2),
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the sprite, the 2D screen or the tag were not drawn as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing asset`;
      return null;
    },
  });
} finally {
  server.close();
}
