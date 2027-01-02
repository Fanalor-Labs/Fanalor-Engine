// Decals on 3D surfaces in the browser: `cargo xtask dist --web` of
// decals3d.build.ron, opened on WebGPU and on WebGL2 — the lit shader reads
// one uniform block of decals and the sets each mesh takes of them, and its
// thirteenth texture, the atlas the pictures were drawn into with their
// levels, `textureSampleLevel` in a loop. The colours and the places below are
// what the native headless frame draws
// (crates/fanalor-core/tests/decals3d_scene.rs, at this size).
//
//   node crates/fanalor-player/web/test/decals3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-decals3d). See harness.mjs for what
// it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-decals3d");
const site = build({ out, manifest: "decals3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // The area's line over the floor and the step (natively 4 452 pixels).
  ring: [217, 151, 89],
  // The floor and the step's top in the area (natively 44 185).
  inside: [143, 108, 96],
  // A picture's black, on the floor by the crate (natively 1 900).
  scorch: [28, 27, 30],
  // A texture that would not load.
  magenta: [255, 0, 255],
};
const at = (f, x, y) => Math.abs(f.x - x) < 6 && Math.abs(f.y - y) < 6;
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "decals3d",
    paced: true,
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.ring.count > 4_000 && f.ring.count < 4_900 && at(f.ring, 578, 282)
          && f.inside.count > 42_000 && f.inside.count < 46_000 && at(f.inside, 575, 261)
          && f.scorch.count > 1_500 && f.scorch.count < 2_300 && at(f.scorch, 292, 235),
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the ring, the area or the scorch did not draw as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing texture`;
      return null;
    },
  });
} finally {
  server.close();
}
