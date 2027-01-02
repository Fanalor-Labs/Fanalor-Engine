// 3D particles in the browser: `cargo xtask dist --web` of
// particles3d.build.ron, opened on WebGPU and on WebGL2 — an instanced draw
// an emitter, its stream of six attributes the same on both. A still green
// ring before a wall, a cyan one behind it that must not show, and two of
// an additive emitter adding up to violet on black, all through no tone
// curve, so each reads back in its own colour. What the native headless
// frame draws (crates/fanalor-core/tests/particles3d_scene.rs).
//
//   node crates/fanalor-player/web/test/particles3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-particles3d). See harness.mjs for
// what it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-particles3d");
const site = build({ out, manifest: "particles3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  before: encode([0.1, 0.8, 0.1]),
  behind: encode([0.2, 0.9, 1.0]),
  added: encode([0.6, 0.0, 0.8]),
  // A texture or mesh that did not load.
  magenta: [255, 0, 255],
};
const near = (a, b, by) => Math.abs(a - b) <= by;
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "particles3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.before.count > 3_000 && f.before.count < 8_000
          && near(f.before.x, 246, 4) && near(f.before.y, 231, 4)
          && f.added.count > 3_000 && f.added.count < 8_000
          && near(f.added.x, 761, 4) && near(f.added.y, 231, 4),
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the emitters were not drawn as natively";
      if (found.behind.count > 0) return `${found.behind.count} pixels of the emitter behind the wall`;
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing asset`;
      return null;
    },
  });
} finally {
  server.close();
}
