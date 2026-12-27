// The clipboard's keys in a text field, in the browser: Ctrl+V puts the
// page's clipboard in the focused field, Ctrl+A and Ctrl+C put the field's
// text back on it, Ctrl+X empties the field. On WebGPU and WebGL2.
//
//   node crates/fanalor-player/web/test/clipboard.mjs [--skip-build] [--out DIR]
//
// What it pins
// (docs/decisions/d166-a-field-copies-and-pastes-by-the-system-s-keys.md):
// the browser's `paste` event fires although winit prevents every other
// key's default, once a press; its text reaches the field; a copy a frame
// after its key is still within the page's activation, which
// `navigator.clipboard.writeText` asks for. The field is read by copying
// it: what the test reads back came through both.
//
// Builds into DIR (default: target/web-clipboard). See harness.mjs for
// what it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-clipboard");
const site = build({
  out,
  manifest: "crates/fanalor-player/web/test/fixtures/clipboard.build.ron",
  skipBuild,
});

const colours = { field: encode([0.85, 0.55, 0.3]) };
const INVITATION = `fan://${"7Qk2".repeat(31)}`;

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "clipboard",
    pageOptions: { permissions: ["clipboard-read", "clipboard-write"] },
    check: async (page) => {
      const drawn = await waitFor(page, colours, (f) => f.field.count > 5000);
      if (!drawn.ok) return `the field was not drawn: ${JSON.stringify(drawn.found)}`;

      // Set as another program would, and read as the test, not the game.
      const put = (text) => page.evaluate((t) => navigator.clipboard.writeText(t), text);
      const held = () => page.evaluate(() => navigator.clipboard.readText());
      // Each key given its frames: SwiftShader draws a few a second.
      const press = async (keys) => {
        for (const key of keys) {
          await page.keyboard.press(key);
          await page.waitForTimeout(400);
        }
      };
      // Whether the page's own keys are still prevented: Ctrl+V alone is
      // let through, and only while it is handled.
      await page.evaluate(() => {
        window.unprevented = [];
        window.addEventListener("keydown", (event) => {
          if (!event.defaultPrevented) window.unprevented.push(event.key);
        });
      });

      await put(`${INVITATION}\n`);
      // With no field focused, a paste goes nowhere.
      await press(["Control+v"]);
      await page.mouse.click(300, 60);
      await page.waitForTimeout(400);
      await press(["<", "Control+v", ">"]);
      await put("nothing copied");
      await press(["Control+a", "Control+c"]);
      const copied = await held();
      console.log(`copied from the field: ${copied}`);
      if (copied !== `<${INVITATION}>`) return `the field did not hold "<${INVITATION}>"`;

      // Cut, then pasted twice by the older key: two copies.
      await press(["Control+x", "Shift+Insert", "Shift+Insert"]);
      await put("nothing copied");
      await press(["Control+a", "Control+c"]);
      const twice = await held();
      console.log(`after the cut and two pastes: ${twice}`);
      if (twice !== `<${INVITATION}>`.repeat(2)) return "the cut or its pastes went wrong";

      const unprevented = await page.evaluate(() => window.unprevented);
      console.log(`let through: ${JSON.stringify(unprevented)}`);
      if (JSON.stringify(unprevented) !== JSON.stringify(["v", "v", "Insert", "Insert"])) {
        return "more keys than the pastes' reached the browser";
      }
      return null;
    },
  });
} finally {
  server.close();
}
