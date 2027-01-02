// Textures with layers in the browser: `cargo xtask dist --web` of
// fixtures/layers3d.build.ron — a web-test fixture, not a sample — on WebGPU
// and on WebGL2. Seven strips, one a material whose texture has 1, 2, 5, 6, 7,
// 8 and 12 layers, a band a layer; GL takes a texture of one layer for a plain
// one and a square one of six or twelve for a cube, which the engine never
// makes. Under them the engine's ground (assets/materials/ground.wgsl) of eight
// layers by two pictures of weights, each layer in the eighth where its weight
// is 1. Every band's middle is read and held to what the native frame draws
// there (crates/fanalor-core/tests/layers3d.rs prints it).
//
//   node crates/fanalor-player/web/test/layers3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-layers3d). See harness.mjs for what
// it needs installed.

import { build, onEveryBackend, options, pixels, serve } from "./harness.mjs";

const { skipBuild, out } = options("web-layers3d");
const site = build({
  out,
  manifest: "crates/fanalor-player/web/test/fixtures/layers3d.build.ron",
  skipBuild,
});

// Each strip's layers, from the top, and the ground's under them.
const strips = [1, 2, 5, 6, 7, 8, 12, 8];
// The twelve layers' colours through the camera's AgX.
const colours = [
  [80, 213, 78], [82, 201, 136], [104, 189, 199], [93, 187, 53], [107, 170, 131], [131, 158, 200],
  [142, 146, 34], [153, 126, 130], [167, 121, 201], [188, 92, 36], [193, 78, 133], [198, 94, 202],
];
// Where the fixture puts each band's middle: 100 pixels a metre, 9 m across.
const bands = strips.flatMap((layers, strip) =>
  Array.from({ length: layers }, (_, layer) => ({
    what: strip === 7 ? `the ground's layer ${layer}` : `layer ${layer} of ${layers}`,
    layer,
    x: Math.floor(30 + ((layer + 0.5) / layers) * 900),
    y: Math.floor(270 + 100 * (strip === 7 ? 2.0 : -2.35 + 0.55 * strip)),
  })));

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "layers3d",
    check: async (page) => {
      let wrong = [];
      let worst = 0;
      for (const deadline = Date.now() + 60_000; Date.now() < deadline; await page.waitForTimeout(500)) {
        const read = await pixels(page, bands);
        const off = read.map((rgb, i) =>
          Math.max(...rgb.map((c, channel) => Math.abs(c - colours[bands[i].layer][channel]))));
        worst = Math.max(...off);
        wrong = bands.filter((_, i) => off[i] > 2).map((band) => `${band.what}: ${read[bands.indexOf(band)]}`);
        if (wrong.length === 0) break;
      }
      console.log(`${bands.length} bands, at most ${worst} of 255 off`);
      return wrong.length === 0 ? null : wrong.join("; ");
    },
  });
} finally {
  server.close();
}
