// Ambient occlusion and soft particles in the browser: `cargo xtask dist
// --web` of fixtures/occlusion.build.ron, whose project asks for what is
// off by default there, opened on WebGPU and on WebGL2. Its opaque
// surfaces' depth is drawn by a pass of its own and read by the next ones
// as a texture, through a nearest sampler: a `textureLoad` of a depth reads
// 0 on WebGL2, and then nothing would be dark and every puff be whole. At the
// left a board whose material reads all the textures a lit surface may. The
// pixels below are what the native headless frame draws
// (crates/fanalor-core/tests/occlusion3d.rs, which holds it to the same).
//
//   node crates/fanalor-player/web/test/occlusion3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-occlusion3d). See harness.mjs for
// what it needs installed.

import { build, onEveryBackend, options, pixels, serve } from "./harness.mjs";

const { skipBuild, out } = options("web-occlusion3d");
const site = build({
  out, skipBuild, manifest: "crates/fanalor-player/web/test/fixtures/occlusion.build.ron",
});

// Where, and the colour natively.
const points = {
  "the open wall": [300, 100, [174, 174, 174]],
  "the open floor": [480, 500, [174, 174, 174]],
  "where they meet": [620, 358, [153, 153, 153]],
  "the box's foot": [480, 408, [152, 152, 152]],
  "the wall under the panel": [780, 151, [158, 158, 158]],
  "the hard puff by the floor": [184, 430, [207, 177, 117]],
  "the soft one's middle": [776, 384, [204, 176, 127]],
  "the soft one by the floor": [776, 424, [182, 174, 167]],
  "the lamp on the board's layers": [136, 100, [141, 187, 158]],
  "the stick's shadow there": [136, 68, [85, 139, 104]],
  "its fourth texture": [178, 110, [153, 74, 42]],
  "its fourth texture by the ledge": [178, 146, [137, 61, 31]],
  "the board's decal": [80, 126, [84, 138, 104]],
  "the decal by the ledge": [90, 145, [73, 126, 92]],
};
const wanted = Object.entries(points);
const unlike = (colours) => wanted.filter(
  ([, [, , want]], i) => want.some((c, j) => Math.abs(c - colours[i][j]) > 4),
);

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "occlusion3d",
    paced: true,
    check: async (page) => {
      const deadline = Date.now() + 60_000;
      let colours;
      do {
        await page.waitForTimeout(500);
        colours = await pixels(page, wanted.map(([, [x, y]]) => ({ x, y })));
      } while (unlike(colours).length > 0 && Date.now() < deadline);
      console.log(`on screen: ${JSON.stringify(colours)}`);
      const wrong = unlike(colours).map(([name]) => name);
      return wrong.length === 0 ? null : `not as natively: ${wrong.join(", ")}`;
    },
  });
} finally {
  server.close();
}
