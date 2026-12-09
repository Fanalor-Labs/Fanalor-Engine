// A lost GPU device in the browser (stage 165): the platformer on WebGPU,
// its device destroyed from the page after the first frame — what
// Chromium's ANGLE GL path does on its own when it cannot share the
// canvas. Five seconds later the page has logged no panic, and the status
// line tells the player what happened. WebGL2 has no device to destroy, so
// only WebGPU runs.
//
// The platformer because its HUD (Save, Fullscreen) is a sprite batch
// uploaded fresh each frame, the upload that panicked on the live page
// (ANGLE's GL path). Destroyed here, on Vulkan, Chromium still hands out
// a mapped buffer and the old upload did not panic: what fails without
// the stage is the status line, which said nothing.
//
//   node crates/fanalor-player/web/test/device-lost.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-play, play.mjs's build, which CI
// reuses with --skip-build). See harness.mjs for what it needs installed.

import { BACKENDS, build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-play");
const site = build({ out, manifest: "platformer.build.ron", skipBuild });

/// What the engine puts in the page's status line once the device is lost
/// (`fanalor-core`, `app/device_lost.rs`).
const STOPPED = "the GPU stopped; reload the page";
/// How long the page runs on after the loss.
const AFTER_MS = 5_000;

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
      await page.waitForTimeout(AFTER_MS);

      const panics = consoleLines.filter((line) => line.includes("panicked"));
      const [text, state] = await page.$eval("#fanalor-status", (e) => [e.textContent, e.dataset.state]);
      const said = consoleLines.filter((line) => line.includes("the GPU device was lost"));
      console.log(`${AFTER_MS / 1000} s on: ${panics.length} panic line(s); status "${text}" (${state}); `
        + `the loss said ${said.length} time(s)`);
      if (panics.length > 0) return `${panics.length} "panicked" line(s) after the loss`;
      if (text !== STOPPED || state !== "shown") return `the status line says "${text}" (${state})`;
      if (said.length !== 1) return `the loss was said ${said.length} times, not once`;
      return null;
    },
  });
} finally {
  server.close();
}
