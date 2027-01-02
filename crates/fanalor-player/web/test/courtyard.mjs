// The courtyard (games/courtyard, the 3D sample) in a browser: its web
// build, as `cargo xtask dist --web` ships it, opened on WebGPU and on
// WebGL2 — the whole frame drawn, shadows, sky, billboard and HUD, and in
// it the minimap: a top-down `Camera3D` drawn into a render texture the
// HUD shows, 200 × 200 pinned 16 points in from the top-right corner. Its
// clear colour rings the yard's ground, flagstones and moss, two layers of
// one material; the frame has ~8 300 border pixels, ~12 000 near the
// flagstones' commonest colour and ~1 900 near the moss's, those of the
// ground outside the minimap among them (its middle is (844, 116) on this
// 960 × 540 page).
//
//   node crates/fanalor-player/web/test/courtyard.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-courtyard). See harness.mjs for
// what it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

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
        (f) => f.border.count > 5_000 && near(f.border.x, 844, 8) && near(f.border.y, 116, 8)
          && f.paving.count > 5_000 && f.moss.count > 600,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the minimap's render texture was not drawn on the HUD as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing asset`;
      return null;
    },
  });
} finally {
  server.close();
}
