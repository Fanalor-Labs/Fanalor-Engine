// A skinned character in the browser: `cargo xtask dist --web` of
// skinned3d.build.ron, opened on WebGPU and on WebGL2 — models/walker.gltf's
// leg, read from the asset pack, placed as a model prefab, its walk bending
// the knee a quarter turn and holding it there. The leg is unlit through no
// tone curve, so it reads back in its own colour; drawn bent, its pixels sit
// left of the middle and below it, where a leg drawn straight (a skin that
// did not bind, a palette WebGL2 could not hold) would centre on the screen.
// What the native headless frame draws (crates/fanalor-core/tests/skinned3d.rs).
//
//   node crates/fanalor-player/web/test/skinned3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-skinned3d). See harness.mjs for what
// it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-skinned3d");
const site = build({ out, manifest: "skinned3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // The leg's unlit linear (0.8, 0.2, 0.05), encoded.
  leg: encode([0.8, 0.2, 0.05]),
  // A mesh no loaded model provides.
  magenta: [255, 0, 255],
};
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "skinned3d",
    check: async (page) => {
      // Straight, the leg's pixels centre on (480, 270); bent, the shin
      // swings left and the knee drops below the middle.
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.leg.count > 5_000 && f.leg.x < 460 && f.leg.y > 290,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the leg did not draw bent as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing mesh`;
      return null;
    },
  });
} finally {
  server.close();
}
