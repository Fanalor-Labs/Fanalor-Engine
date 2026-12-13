// A lost GPU device in the browser (stage 165, decision d158): the
// platformer on WebGPU, its device destroyed from the page after the first
// frame — what Chromium's ANGLE GL path does on its own when it cannot
// share the canvas. The engine makes a device again and draws on: the page
// logs no panic, says the loss and the recovery once each, its status line
// is hidden again, and the level is on screen again. WebGL2 has no device
// to destroy, so only WebGPU runs.
//
// The platformer because its HUD (Save, Fullscreen) is a sprite batch
// uploaded fresh each frame, the upload that panicked on the live page
// (ANGLE's GL path), and because its sprites, tiles and text all need
// their textures made again.
//
//   node crates/fanalor-player/web/test/device-lost.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-play, play.mjs's build, which CI
// reuses with --skip-build). See harness.mjs for what it needs installed.

import { BACKENDS, build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-play");
const site = build({ out, manifest: "platformer.build.ron", skipBuild });

/// What the engine logs once the device is made again
/// (`fanalor-core`, `app/recovery.rs`).
const MADE_AGAIN = "the GPU device was made again";
/// How long the page may take to draw again after the loss.
const RECOVER_MS = 10_000;

const server = await serve(site);
// The two crates left of the start, as the frame stores them (play.mjs).
const colours = { crates: encode([0.85, 0.55, 0.3]) };
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "device-lost",
    backends: BACKENDS.filter((backend) => backend.name === "WebGPU"),
    // WebGPU is the only backend: skipping it must not pass.
    mustRun: true,
    // Every device the page asks for, kept where the test can reach it.
    initScript: () => {
      window.__fanalorDevices = [];
      if (!window.GPUAdapter) return;
      const request = GPUAdapter.prototype.requestDevice;
      GPUAdapter.prototype.requestDevice = async function (...args) {
        const device = await request.apply(this, args);
        window.__fanalorDevices.push(device);
        return device;
      };
    },
    // The engine says the loss once, as an error.
    allowError: (line) => line.includes("the GPU device was lost"),
    check: async (page, _backend, consoleLines) => {
      const { ok, found } = await waitFor(page, colours, (f) => f.crates.count > 300);
      console.log(`first frame: ${JSON.stringify(found)}`);
      if (!ok) return "the level's first frame was not on screen";

      const destroyed = await page.evaluate(() => {
        for (const device of window.__fanalorDevices) device.destroy();
        return window.__fanalorDevices.length;
      });
      console.log(`destroyed ${destroyed} device(s)`);
      if (destroyed < 1) return "the page asked for no WebGPU device to destroy";
      const lostAt = Date.now();
      while (Date.now() - lostAt < RECOVER_MS
        && !consoleLines.some((line) => line.includes(MADE_AGAIN))) {
        await page.waitForTimeout(250);
      }
      const recoveredMs = Date.now() - lostAt;
      // A few frames drawn on the new device.
      await page.waitForTimeout(1_000);
      const again = await waitFor(page, colours, (f) => f.crates.count > 300, 5_000);

      const panics = consoleLines.filter((line) => line.includes("panicked"));
      const [text, state] = await page.$eval("#fanalor-status", (e) => [e.textContent, e.dataset.state]);
      const said = consoleLines.filter((line) => line.includes("the GPU device was lost"));
      const made = consoleLines.filter((line) => line.includes(MADE_AGAIN));
      console.log(`${recoveredMs} ms to recover: ${panics.length} panic line(s); status "${text}" (${state}); `
        + `the loss said ${said.length} time(s), the recovery ${made.length}; `
        + `after: ${JSON.stringify(again.found)}`);
      if (panics.length > 0) return `${panics.length} "panicked" line(s) after the loss`;
      if (said.length !== 1) return `the loss was said ${said.length} times, not once`;
      if (made.length !== 1) return `the recovery was said ${made.length} times, not once`;
      if (state !== "hidden") return `the status line still says "${text}" (${state})`;
      if (!again.ok) return "the level was not on screen again after the recovery";
      return null;
    },
  });
} finally {
  server.close();
}
