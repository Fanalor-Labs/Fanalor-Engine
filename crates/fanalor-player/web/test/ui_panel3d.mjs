// World-space UI in the browser: `cargo xtask dist --web` of
// ui_panel3d.build.ron, opened on WebGPU and on WebGL2 — a UI panel in the
// 3D world, its UI drawn into a texture of its own and shown on a quad
// seen square on, 400 pixels a metre, unlit through no tone curve, so
// each colour reads back as authored. What the native headless frame
// draws (crates/fanalor-core/tests/ui_panel3d_scene.rs): the red corner
// 100 × 50 round (330, 195), the green bar 380 × 40 round (480, 340).
//
//   node crates/fanalor-player/web/test/ui_panel3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-ui-panel3d). See harness.mjs for
// what it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-ui-panel3d");
const site = build({ out, manifest: "ui_panel3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  red: encode([1.0, 0.0, 0.0]),
  green: encode([0.1, 0.8, 0.1]),
  // A texture or mesh that did not load.
  magenta: [255, 0, 255],
};
const near = (a, b, by) => Math.abs(a - b) <= by;
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "ui_panel3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => near(f.red.count, 5_000, 200) && near(f.red.x, 330, 2) && near(f.red.y, 195, 2)
          && near(f.green.count, 15_200, 500) && near(f.green.x, 480, 2)
          && near(f.green.y, 340, 2),
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the panel was not drawn as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing asset`;
      return null;
    },
  });
} finally {
  server.close();
}
