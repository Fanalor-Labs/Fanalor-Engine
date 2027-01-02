// Point and spot lights' shadows in the browser: `cargo xtask dist --web`
// of lamps3d.build.ron, opened on WebGPU and on WebGL2 — a torch and a lamp
// casting through seven tiles of the shadow map's one layer for them, its
// other layer there because GL makes a one-layer texture no array. Each tile
// is a viewport of one depth attachment, drawn in a pass of its own; the lit
// shader picks it by the light and the way to it, and compares four taps in
// a branch in a loop — `textureGrad` in GLSL ES 300. The colours below are
// what the native headless frame draws (crates/fanalor-core/tests/
// lamp_shadows3d.rs's sample at this size).
//
//   node crates/fanalor-player/web/test/lamps3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-lamps3d). See harness.mjs for what
// it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-lamps3d");
const site = build({ out, manifest: "lamps3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // Stone no lamp reaches: the pillars' shadows on the wall, the crates' on
  // the floor (natively 67 073 pixels; 5 301 with the shadows off).
  shadow: [21, 29, 49],
  // The floor in the lamp's cone (natively 2 998).
  lamp: [116, 120, 130],
  // The floor by the torch, its post casting nothing (natively 3 755).
  torch: [169, 138, 102],
  // A texture that would not load.
  magenta: [255, 0, 255],
};
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "lamps3d",
    paced: true,
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.shadow.count > 60_000 && f.shadow.count < 75_000
          && f.lamp.count > 2_000 && f.lamp.x > 690 && f.lamp.x < 780
          && f.torch.count > 3_000 && f.torch.x > 340 && f.torch.x < 440,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the shadows, the lamp's or the torch's light did not draw as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing texture`;
      return null;
    },
  });
} finally {
  server.close();
}
