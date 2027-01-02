// The quality a browser starts at, on WebGPU and on WebGL2: medium on a
// computer, low on a phone — told apart by what points at the page, a mouse
// or a finger. `cargo xtask dist --web` of fixtures/occlusion.build.ron,
// whose project has ambient occlusion at medium and says nothing of low.
//
// The page's console says what 3D is drawn by. On screen, medium's corner is
// darkened and the stick before the lamp casts on the board; low's corner is
// as light as the open wall, and the lamp has no shadow.
//
//   node crates/fanalor-player/web/test/quality3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-quality3d; CI reuses occlusion3d.mjs's
// target/web-occlusion3d with --skip-build). See harness.mjs for what it
// needs installed.

import { build, onEveryBackend, options, pixels, serve } from "./harness.mjs";

const { skipBuild, out } = options("web-quality3d");
const site = build({
  out, skipBuild, manifest: "crates/fanalor-player/web/test/fixtures/occlusion.build.ron",
});

// The scene's picture is 960 x 540.
const points = [
  { x: 300, y: 100 }, // the open wall
  { x: 620, y: 358 }, // where it meets the floor
  { x: 136, y: 100 }, // the lamp on the board
  { x: 136, y: 68 }, // the stick's shadow there
];

const pages = [
  {
    name: "quality3d-computer",
    says: "3D at Medium quality: msaa 4, anisotropy 4, shadow_resolution 2048, "
      + "lamp_shadow_tiles 8, decal_limit 256, ambient_occlusion on",
    dark: true,
    pageOptions: {},
  },
  {
    name: "quality3d-phone",
    says: "3D at Low quality: msaa 1, anisotropy 2, shadow_resolution 1024, "
      + "lamp_shadow_tiles 0, decal_limit 64, ambient_occlusion off",
    dark: false,
    pageOptions: { hasTouch: true, isMobile: true },
  },
];

/// What is wrong with the four colours, or null.
function wrong([wall, corner, lit, shadowed], dark) {
  if (Math.abs(wall[1] - 174) > 4) return `the open wall is ${wall}`;
  const corners = wall[1] - corner[1];
  if (dark ? corners < 12 : corners > 4) return `the corner is ${corners} levels darker than the wall`;
  const shadow = lit[1] - shadowed[1];
  if (dark ? shadow < 30 : shadow > 30) return `the stick's shadow is ${shadow} levels darker than the board`;
  return null;
}

const server = await serve(site);
try {
  for (const { name, says, dark, pageOptions } of pages) {
    console.log(`\n${name}`);
    await onEveryBackend({
      site,
      url: server.url,
      name,
      paced: true,
      pageOptions,
      check: async (page, _backend, consoleLines) => {
        const deadline = Date.now() + 60_000;
        let colours;
        do {
          await page.waitForTimeout(500);
          colours = await pixels(page, points);
        } while (wrong(colours, dark) && Date.now() < deadline);
        console.log(`on screen: ${JSON.stringify(colours)}`);
        if (!consoleLines.some((line) => line.includes(says))) return `the console does not say "${says}"`;
        return wrong(colours, dark);
      },
    });
  }
} finally {
  server.close();
}
