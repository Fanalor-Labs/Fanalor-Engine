// The courtyard (games/courtyard, the 3D sample) in a browser: its web
// build, as `cargo xtask dist --web` ships it, opened on WebGPU and on
// WebGL2 — the whole frame drawn, shadows, sky, billboard and HUD, and in
// it the minimap: a top-down `Camera3D` drawn into a render texture the
// HUD shows, 200 × 200 pinned 16 points in from the top-right corner. Its
// clear colour rings the yard's ground, flagstones and moss, two layers of
// one material: in the minimap alone ~7 600 border pixels, whose middle is
// (844, 116) on this 960 × 540 page, ~10 000 near the flagstones' commonest
// colour and ~1 900 near the moss's. Outside it the torch's light takes the
// wall behind through the same greys as it flickers.
//
//   node crates/fanalor-player/web/test/courtyard.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-courtyard). See harness.mjs for
// what it needs installed.

import { build, measure, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-courtyard");
const site = build({ out, manifest: "games/courtyard/build.ron", skipBuild });

const server = await serve(site);
// sRGB as the native frame reads them back: through the minimap camera's
// tone curve, so measured rather than encoded.
const colours = {
  border: [71, 78, 90],
  paving: [122, 114, 98],
  moss: [78, 102, 46],
  // A texture or mesh that did not load.
  magenta: [255, 0, 255],
};
const minimap = { x: 744, y: 16, width: 200, height: 200 };
const near = (a, b, by) => Math.abs(a - b) <= by;
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "courtyard",
    paced: true,
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.border.count > 5_000 && near(f.border.x, 844, 4) && near(f.border.y, 116, 4)
          && f.paving.count > 8_000 && f.moss.count > 1_500,
        undefined,
        minimap,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the minimap's render texture was not drawn on the HUD as natively";
      const { magenta } = await measure(page, { magenta: colours.magenta });
      if (magenta.count > 0) return `${magenta.count} pixels of a missing asset`;
      return null;
    },
  });
} finally {
  server.close();
}
