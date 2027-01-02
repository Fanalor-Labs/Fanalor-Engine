// What the web tests share: building a page, serving it, opening it in
// Chromium on each GPU backend, and reading colours off a screenshot.
//
// Needs `wasm-bindgen` (the CLI, the same version as the crate in
// Cargo.lock), Node and Playwright with a Chromium.

import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, extname, join, normalize, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const here = dirname(fileURLToPath(import.meta.url));
export const workspace = resolve(here, "../../../..");

/// `--skip-build` and `--out DIR` from the command line, with `name` the
/// default folder under `target/`: where `cargo xtask dist --web` writes.
export function options(name) {
  const args = process.argv.slice(2);
  const outAt = args.indexOf("--out");
  return {
    skipBuild: args.includes("--skip-build"),
    out: resolve(outAt >= 0 ? args[outAt + 1] : join(workspace, "target", name)),
  };
}

function run(command, commandArgs) {
  console.log(`$ ${command} ${commandArgs.join(" ")}`);
  execFileSync(command, commandArgs, { cwd: workspace, stdio: "inherit" });
}

/// The web build of `manifest` under `out`, made with `cargo xtask dist
/// --web` — the command a person ships with — unless `skipBuild`; the
/// folder it is in either way.
export function build({ out, manifest, skipBuild }) {
  if (!skipBuild) {
    run("cargo", ["xtask", "dist", "--web", "--manifest", join(workspace, manifest), "--out", out]);
  }
  const folders = existsSync(out) ? readdirSync(out).filter((name) => name.endsWith("-web")) : [];
  if (folders.length !== 1) {
    throw new Error(`expected one web build in ${out}, found ${folders.length}; run without --skip-build`);
  }
  return join(out, folders[0]);
}

/// Serves `site` on a free local port, plus `/probe`, a bare canvas.
/// The smallest static server that gives a wasm file the type
/// `WebAssembly.instantiateStreaming` insists on.
export async function serve(site) {
  if (!existsSync(join(site, "index.html"))) {
    throw new Error(`no page at ${site}; run without --skip-build`);
  }
  const types = {
    ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm",
    ".pak": "application/octet-stream",
  };
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    if (path === "/probe") {
      response.writeHead(200, { "content-type": "text/html" });
      response.end("<!doctype html><canvas width=64 height=64></canvas>");
      return;
    }
    const file = normalize(join(site, path === "/" ? "index.html" : path));
    if (!file.startsWith(site + sep) || !existsSync(file)) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
    response.end(readFileSync(file));
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  return { url: `http://127.0.0.1:${server.address().port}/`, close: () => server.close() };
}

/// Playwright from wherever it is installed: the project has no package.json.
export function playwright() {
  const require = createRequire(import.meta.url);
  try {
    return require("playwright");
  } catch {
    return require(execFileSync("npm", ["root", "-g"]).toString().trim() + "/playwright");
  }
}

// Both GPU paths, on SwiftShader so no GPU is needed. WebGPU presents
// through Vulkan: on ANGLE's GL path headless Chromium cannot back a WebGPU
// canvas and loses the device on its first frame. WebGL2 is what a browser
// without WebGPU gets, so it runs with WebGPU off.
export const BACKENDS = [
  {
    name: "WebGPU",
    expect: "backend: BrowserWebGpu",
    // Whether this Chromium can show a WebGPU canvas at all, asked in plain
    // JavaScript before the game is: some builds headless cannot (the swap
    // chain's shared image is refused and the device lost), which is the
    // machine's limit, not the engine's.
    probe: true,
    args: [
      "--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-vulkan=swiftshader",
      "--use-angle=vulkan", "--enable-unsafe-swiftshader",
    ],
  },
  {
    name: "WebGL2",
    expect: "backend: Gl",
    args: ["--enable-unsafe-swiftshader", "--use-angle=swiftshader", "--disable-features=WebGPU"],
  },
];

// Run in a page before it: no frame is asked for until the GPU has drawn the
// last. On a software GPU a frame of a lit 3D scene takes most of a second and
// Chromium 153 lets a page queue them by the dozen, so a screenshot, which
// waits its turn, took 20 s where one frame takes one, and on a slow runner
// past Playwright's 30. What is drawn is the same.
function pace() {
  let drawn = () => Promise.resolve();
  const contextOf = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
    const gl = contextOf.call(this, kind, ...rest);
    if (kind === "webgl2" && gl) {
      drawn = () => new Promise((ready) => {
        const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
        gl.flush();
        const look = () => {
          if (fence && !gl.isContextLost() && gl.getSyncParameter(fence, gl.SYNC_STATUS) !== gl.SIGNALED) {
            setTimeout(look, 4);
            return;
          }
          gl.deleteSync(fence);
          ready();
        };
        look();
      });
    }
    return gl;
  };
  if (window.GPUAdapter) {
    const deviceOf = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function (...rest) {
      const device = await deviceOf.apply(this, rest);
      drawn = () => device.queue.onSubmittedWorkDone().catch(() => {});
      return device;
    };
  }
  const ask = window.requestAnimationFrame.bind(window);
  const cancel = window.cancelAnimationFrame.bind(window);
  // A page's own number of a frame it waits for → the browser's, or null
  // before it is asked.
  const waiting = new Map();
  let last = 0;
  window.requestAnimationFrame = (frame) => {
    const id = ++last;
    waiting.set(id, null);
    drawn().then(() => {
      if (!waiting.has(id)) return;
      waiting.set(id, ask((time) => {
        waiting.delete(id);
        frame(time);
      }));
    });
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    const asked = waiting.get(id);
    waiting.delete(id);
    if (asked != null) cancel(asked);
  };
}

/// Runs `check(page, backend, consoleLines)` on every backend the machine
/// can show — or on `backends`, a subset of them — and exits: non-zero,
/// with each page's console, when one failed. `check` returns what went
/// wrong, or null; `consoleLines` is the page's console so far, each line
/// `[type] text`. A page that logs an error `allowError(line)` does not
/// expect, or whose adapter is not the backend's, fails too; so does a run
/// that skipped every backend, when `mustRun`. `paced` holds each of the
/// page's frames until the GPU has drawn the last, for a scene heavy enough
/// that a screenshot would wait for a queue of them.
export async function onEveryBackend({
  site, url, name, initScript, check, pageOptions = {}, backends = BACKENDS, allowError = () => false,
  mustRun = false, paced = false,
}) {
  const pw = playwright();
  const failures = [];
  let ran = 0;
  for (const backend of backends) {
    if (backend.probe && !(await canPresentWebGpu(pw, backend, url))) {
      console.log(`\n== ${backend.name}: SKIPPED — this Chromium cannot present a WebGPU canvas headless`);
      continue;
    }
    ran += 1;
    console.log(`\n== ${backend.name}`);
    const browser = await pw.chromium.launch({ args: backend.args });
    const page = await browser.newPage({ viewport: { width: 960, height: 540 }, ...pageOptions });
    if (paced) await page.addInitScript(pace);
    if (initScript) await page.addInitScript(initScript);
    const consoleLines = [];
    page.on("console", (message) => consoleLines.push(`[${message.type()}] ${message.text()}`));
    page.on("pageerror", (error) => consoleLines.push(`[pageerror] ${error.message}`));

    let failure = null;
    try {
      await page.goto(url);
      await page.waitForSelector("canvas", { timeout: 60_000 });
      failure = await check(page, backend, consoleLines);
    } catch (error) {
      failure = String(error);
    }
    const shot = join(site, `${name}-${backend.name.toLowerCase()}.png`);
    // One that cannot be taken is a failure too, but not in place of what the
    // check found, nor of the page's console.
    let unseen = null;
    try {
      writeFileSync(shot, await page.screenshot());
    } catch (error) {
      unseen = `no last screenshot: ${error}`;
      failure = failure ? `${failure}\n  and ${unseen}` : unseen;
    }
    await browser.close();
    console.log(`page console:\n  ${consoleLines.join("\n  ")}`);
    console.log(unseen ?? `screenshot: ${shot}`);

    const errors = consoleLines.filter(
      (l) => (l.startsWith("[error]") || l.startsWith("[pageerror]")) && !allowError(l),
    );
    if (!failure && errors.length > 0) failure = `the page logged ${errors.length} error(s)`;
    if (!failure && !consoleLines.some((line) => line.includes(backend.expect))) {
      failure = `the adapter is not on ${backend.name} (no "${backend.expect}" in the log)`;
    }
    if (failure) failures.push(`${backend.name}: ${failure}`);
  }
  // A test only one backend can run proves nothing when that one is
  // skipped: `mustRun` makes that a failure rather than a vacuous PASS.
  if (mustRun && ran === 0) failures.push("every backend was skipped: nothing was tested");
  if (failures.length > 0) {
    console.error(`FAIL\n  ${failures.join("\n  ")}`);
    process.exit(1);
  }
  console.log("PASS");
}

// Clears a WebGPU canvas a few frames running; false when there is no
// adapter or the device is lost doing it.
async function canPresentWebGpu(pw, backend, url) {
  const browser = await pw.chromium.launch({ args: backend.args });
  try {
    const page = await browser.newPage();
    await page.goto(`${url}probe`);
    return await page.evaluate(async () => {
      const adapter = await navigator.gpu?.requestAdapter();
      if (!adapter) return false;
      const device = await adapter.requestDevice();
      let lost = false;
      device.lost.then(() => { lost = true; });
      const context = document.querySelector("canvas").getContext("webgpu");
      context.configure({ device, format: navigator.gpu.getPreferredCanvasFormat() });
      for (let i = 0; i < 5; i++) {
        const encoder = device.createCommandEncoder();
        encoder.beginRenderPass({
          colorAttachments: [{
            view: context.getCurrentTexture().createView(),
            loadOp: "clear", storeOp: "store", clearValue: { r: 1, g: 0, b: 0, a: 1 },
          }],
        }).end();
        device.queue.submit([encoder.finish()]);
        await new Promise((frame) => requestAnimationFrame(frame));
      }
      await new Promise((settle) => setTimeout(settle, 300));
      return !lost;
    });
  } catch {
    return false;
  } finally {
    await browser.close();
  }
}

/// Linear colour to the 8-bit sRGB a frame stores: a scene's colours are
/// linear and the frame is sRGB, as in a native window.
export function encode(linear) {
  return linear.map((c) => {
    const s = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
    return Math.round(s * 255);
  });
}

/// For each of `colours` (name → sRGB triple), how many pixels of a fresh
/// screenshot are within 6 of it, and the mean x and y of those pixels — of the
/// page's, those inside `within` only, `{ x, y, width, height }`, when given.
/// Decoded in the page itself, which already has a PNG decoder.
export async function measure(page, colours, within = null) {
  const png = await page.screenshot();
  return page.evaluate(async ({ data, colours, within }) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext("2d");
    context.drawImage(image, 0, 0);
    const pixels = context.getImageData(0, 0, image.width, image.height).data;
    const found = Object.fromEntries(Object.keys(colours).map((name) => [name, { count: 0, x: 0, y: 0 }]));
    for (let i = 0; i < pixels.length; i += 4) {
      const [x, y] = [(i / 4) % image.width, Math.floor(i / 4 / image.width)];
      if (within && (x < within.x || y < within.y
        || x >= within.x + within.width || y >= within.y + within.height)) continue;
      for (const [name, [r, g, b]] of Object.entries(colours)) {
        const near = Math.abs(pixels[i] - r) <= 6 && Math.abs(pixels[i + 1] - g) <= 6
          && Math.abs(pixels[i + 2] - b) <= 6;
        if (near) {
          found[name].count += 1;
          found[name].x += x;
          found[name].y += y;
        }
      }
    }
    for (const entry of Object.values(found)) {
      entry.x = entry.count > 0 ? Math.round(entry.x / entry.count) : null;
      entry.y = entry.count > 0 ? Math.round(entry.y / entry.count) : null;
    }
    return found;
  }, { data: png.toString("base64"), colours, within });
}

/// The colour at each of `points` of a fresh screenshot, red, green and blue.
export async function pixels(page, points) {
  const png = await page.screenshot();
  return page.evaluate(async ({ data, points }) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
    context.drawImage(image, 0, 0);
    const all = context.getImageData(0, 0, image.width, image.height);
    return points.map(({ x, y }) => [...all.data.slice((y * all.width + x) * 4).slice(0, 3)]);
  }, { data: png.toString("base64"), points });
}

/// Measures until `ready(found)` holds or `timeout` ms pass; the last
/// measurement either way, and whether it held. `within` is [`measure`]'s.
export async function waitFor(page, colours, ready, timeout = 60_000, within = null) {
  const deadline = Date.now() + timeout;
  let found = {};
  while (Date.now() < deadline) {
    found = await measure(page, colours, within);
    if (ready(found)) return { ok: true, found };
    await page.waitForTimeout(500);
  }
  return { ok: false, found };
}
