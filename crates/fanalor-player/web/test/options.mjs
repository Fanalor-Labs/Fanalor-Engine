// The options kept in the browser as one key: the platformer built for the
// web, 0.5's pair of keys — a version 1 `options.settings.ron` and the HUD
// size's `ui.settings.ron` at 1.15 — put in localStorage and the page
// reloaded; the HUD size is applied from the pair; the options screen
// opened and left writes one version 2 key holding it and removes the
// second; reloaded again, 1.15 comes from that key alone. On WebGPU and
// WebGL2.
//
//   node crates/fanalor-player/web/test/options.mjs [--skip-build] [--out DIR]
//
// What it pins
// (docs/decisions/173a-the-0-4-names-go-and-the-options-are-one-file.md):
// `Settings::load` reads both keys through the saves folder's storage on
// the web as natively, `Settings::save` removes the old key only after the
// new one is written, and `Settings::apply_saved` applies the scale at
// start — it says so in the log, which the page's console carries.
//
// Builds into DIR (default: target/web-options; CI reuses rebind.mjs's
// target/web-rebind with --skip-build). See harness.mjs for what it needs
// installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-options");
const site = build({ out, manifest: "platformer.build.ron", skipBuild });

const colours = { walker: encode([0.35, 0.75, 1.0]), crates: encode([0.85, 0.55, 0.3]) };
// `/<game>/saves/<file>`: the saves folder's rules on the web.
const OPTIONS = "/Fanalor Platformer/saves/options.settings.ron";
const UI = "/Fanalor Platformer/saves/ui.settings.ron";
const APPLIED = "applied the player's options, the HUD size 1.15";

async function settled(page) {
  const first = await waitFor(page, colours, (f) => f.crates.count > 300 && f.walker.count > 200);
  if (!first.ok) return `the level was not drawn: ${JSON.stringify(first.found)}`;
  await page.waitForTimeout(1000);
  return null;
}

/// The page reloaded, drawn again, and whether its start applied 1.15:
/// the console lines since the reload say.
async function reloaded(page, consoleLines) {
  const from = consoleLines.length;
  await page.reload();
  await page.waitForSelector("canvas", { timeout: 60_000 });
  const notDrawn = await settled(page);
  if (notDrawn) return `after the reload, ${notDrawn}`;
  if (!consoleLines.slice(from).some((line) => line.includes(APPLIED))) {
    return `the start did not apply the HUD size 1.15 (no "${APPLIED}" in the log)`;
  }
  return null;
}

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "options",
    check: async (page, _backend, consoleLines) => {
      const notDrawn = await settled(page);
      if (notDrawn) return notDrawn;

      await page.evaluate(([options, ui]) => {
        localStorage.setItem(options, "(version: 1, volumes: {\"music\": 0.4})");
        localStorage.setItem(ui, "(version: 1, scale: 1.15)");
      }, [OPTIONS, UI]);
      const fromPair = await reloaded(page, consoleLines);
      if (fromPair) return `from 0.5's pair: ${fromPair}`;

      // Escape pauses with Resume focused; down to Options, Enter opens
      // it; Escape leaves it, which keeps the options; Escape resumes.
      for (const key of ["Escape", "ArrowDown", "Enter", "Escape", "Escape"]) {
        await page.keyboard.press(key);
        await page.waitForTimeout(300);
      }
      const [kept, old] = await page.evaluate(
        ([options, ui]) => [localStorage.getItem(options), localStorage.getItem(ui)],
        [OPTIONS, UI],
      );
      console.log(`localStorage[${OPTIONS}] = ${kept}`);
      if (!kept || !kept.includes("version: 2")) return "the options screen did not write version 2";
      if (!kept.includes("ui_scale: Some(1.15)")) return "version 2 does not hold the HUD size 1.15";
      if (!kept.includes("\"music\": 0.4")) return "version 2 lost the music volume";
      if (old !== null) return `${UI} is still there after the save`;

      const fromOne = await reloaded(page, consoleLines);
      if (fromOne) return `from version 2 alone: ${fromOne}`;
      return null;
    },
  });
} finally {
  server.close();
}
