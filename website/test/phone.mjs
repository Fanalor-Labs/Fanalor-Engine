// The four game pages on a phone, in both languages: the game's box fits
// the screen, below the sticky header, at 16:9, in portrait and landscape
// and across a rotation; the fullscreen button under it fills the screen
// with the stage, asks for the screen in landscape, keeps it through the
// game's own fullscreen, and the exit button inside comes back, letting the
// orientation go; where the browser has no element fullscreen (an iPhone),
// there is no button; and a short desktop window keeps a usable box.
//
//   node website/test/phone.mjs                  # stub demos, as CI runs it
//   node website/test/phone.mjs --site DIR       # a site assemble.sh built
//   node website/test/phone.mjs --site DIR --game [--only courtyard,platformer]
//
// Without --site it assembles the site (website/assemble.sh) into a
// temporary folder and puts a stub beside each page where a game's web
// build goes: the layout is the page's, not the game's. --game, over a site
// assembled with the real demos, also waits for each game's canvas to take
// the size of its box, after a rotation and in and out of fullscreen.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, extname, join, normalize, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const GAMES = ["platformer", "breakout", "dodge", "courtyard"];
const LANGUAGES = [
  { prefix: "", enter: "Fullscreen", leave: "Exit fullscreen" },
  { prefix: "es/", enter: "Pantalla completa", leave: "Salir de pantalla completa" },
];
const PORTRAIT = { width: 360, height: 780 };
const LANDSCAPE = { width: 780, height: 360 };
// Layout rounds to fractions of a CSS pixel.
const SLACK = 1;

function options() {
  const args = process.argv.slice(2);
  const at = args.indexOf("--site");
  const only = args.indexOf("--only");
  return {
    site: at >= 0 ? resolve(args[at + 1]) : null,
    game: args.includes("--game"),
    games: only >= 0 ? args[only + 1].split(",") : GAMES,
  };
}

/// Playwright from wherever it is installed: the project has no package.json.
function playwright() {
  const require = createRequire(import.meta.url);
  try {
    return require("playwright");
  } catch {
    return require(execFileSync("npm", ["root", "-g"]).toString().trim() + "/playwright");
  }
}

/// The site assembled into a temporary folder, a stub where each game goes.
function assembleWithStubs() {
  const site = join(mkdtempSync(join(tmpdir(), "fanalor-phone-")), "site");
  execFileSync(join(here, "..", "assemble.sh"), [site], { stdio: "inherit" });
  for (const game of GAMES) {
    const demo = join(site, "demos", game);
    mkdirSync(demo, { recursive: true });
    // site.js probes for game.js before it points the frame at the page.
    writeFileSync(join(demo, "game.js"), "");
    writeFileSync(
      join(demo, "index.html"),
      "<!doctype html><meta charset=utf-8><style>html,body{margin:0;height:100%;" +
        "background:#123}</style><canvas style='display:block;width:100%;height:100%'></canvas>",
    );
  }
  return site;
}

async function serve(site) {
  const types = {
    ".html": "text/html", ".css": "text/css", ".js": "text/javascript",
    ".wasm": "application/wasm", ".png": "image/png", ".woff2": "font/woff2",
    ".svg": "image/svg+xml",
  };
  const server = createServer((request, response) => {
    let path = decodeURIComponent(new URL(request.url, "http://x").pathname);
    if (path.endsWith("/")) path += "index.html";
    const file = normalize(join(site, path));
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

/// Where the stage, the header and the frame's own page are, with the stage
/// scrolled to the top of the screen as a reader would.
async function measure(page) {
  return page.evaluate(async () => {
    const frames = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    // A resize is followed a frame later by site.js's new measure of the
    // header, and the stage's size by that: scrolled before, the stage
    // would sit where the old header's bottom was.
    await frames();
    const stage = document.querySelector(".stage");
    stage.scrollIntoView({ block: "start", behavior: "instant" });
    await frames();
    const box = (element) => {
      const r = element.getBoundingClientRect();
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height };
    };
    const frame = stage.querySelector("iframe");
    return {
      stage: box(stage),
      column: box(stage.parentElement),
      header: box(document.querySelector(".top")),
      frame: { width: frame.contentWindow.innerWidth, height: frame.contentWindow.innerHeight },
      inner: { width: innerWidth, height: innerHeight },
      scrollWidth: document.documentElement.scrollWidth,
      fullscreen: (document.fullscreenElement ?? null) === stage,
    };
  });
}

/// What is wrong with the fitted box, or nothing.
function fitted(m, viewport) {
  const wrong = [];
  const { stage } = m;
  if (m.inner.width !== viewport.width) {
    wrong.push(`the page is ${m.inner.width}px wide on a ${viewport.width}px screen`);
  }
  if (m.scrollWidth > m.inner.width) wrong.push(`the page scrolls sideways to ${m.scrollWidth}px`);
  if (stage.left < -SLACK || stage.right > m.inner.width + SLACK) {
    wrong.push(`the stage spans ${stage.left}..${stage.right} across a ${m.inner.width}px screen`);
  }
  if (stage.top < m.header.bottom - SLACK) {
    wrong.push(`the stage's top ${stage.top} is under the header's bottom ${m.header.bottom}`);
  }
  if (stage.bottom > m.inner.height + SLACK) {
    wrong.push(`the stage's bottom ${stage.bottom} is past the screen's ${m.inner.height}`);
  }
  const ratio = stage.width / stage.height;
  if (Math.abs(ratio - 16 / 9) > 0.01) wrong.push(`the stage is ${stage.width}x${stage.height}, not 16:9`);
  const middle = (stage.left + stage.right) / 2;
  const column = (m.column.left + m.column.right) / 2;
  if (Math.abs(middle - column) > SLACK) wrong.push(`the stage is not centred (${middle} vs ${column})`);
  // The game's page inside takes the box (less the stage's 1px border).
  if (Math.abs(m.frame.width - (stage.width - 2)) > 2 || Math.abs(m.frame.height - (stage.height - 2)) > 2) {
    wrong.push(`the frame's page is ${m.frame.width}x${m.frame.height} in a ${stage.width}x${stage.height} stage`);
  }
  return wrong;
}

/// Waits for the game's canvas to be drawn at the size of the frame: its
/// CSS size times the device pixel ratio, or its CSS size alone where the
/// browser reports device pixels as CSS ones (headless Chromium does).
async function canvasFollows(page) {
  const frame = page.frameLocator(".stage iframe");
  const deadline = Date.now() + 10000;
  let last = null;
  while (Date.now() < deadline) {
    last = await frame.locator("body").evaluate(() => {
      const canvas = document.querySelector("canvas");
      if (!canvas) return null;
      return {
        canvas: [canvas.width, canvas.height],
        css: [innerWidth, innerHeight],
        ratio: devicePixelRatio,
      };
    });
    if (last) {
      const [w, h] = last.canvas;
      const near = (scale) =>
        Math.abs(w - last.css[0] * scale) <= 2 && Math.abs(h - last.css[1] * scale) <= 2;
      if (near(1) || near(last.ratio)) return [];
    }
    await page.waitForTimeout(100);
  }
  return [`the game's canvas did not follow its frame: ${JSON.stringify(last)}`];
}

/// Records each call to `screen.orientation.lock` and `unlock` in
/// `window.orientationCalls`. Chromium's own are called through (headless,
/// its lock refuses, as a desktop's does); where there is no
/// `screen.orientation`, a stub that grants the lock stands in.
function recordOrientation() {
  window.orientationCalls = [];
  const record = (name, original) => function (...args) {
    window.orientationCalls.push([name, ...args]);
    return original ? original.apply(this, args) : name === "lock" ? Promise.resolve() : undefined;
  };
  if (typeof ScreenOrientation === "function" && screen.orientation) {
    const proto = ScreenOrientation.prototype;
    proto.lock = record("lock", proto.lock);
    proto.unlock = record("unlock", proto.unlock);
  } else {
    Object.defineProperty(screen, "orientation", {
      configurable: true,
      value: { type: "portrait-primary", angle: 0, lock: record("lock"), unlock: record("unlock") },
    });
  }
}

const orientationCalls = (page) => page.evaluate(() => window.orientationCalls.map((call) => call.join(" ")));

async function open(browser, url, viewport, init) {
  const context = await browser.newContext({
    viewport, isMobile: true, hasTouch: true, deviceScaleFactor: 2,
  });
  await context.addInitScript(recordOrientation);
  if (init) await context.addInitScript(init);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.text().includes("fullscreen")) errors.push(message.text());
  });
  await page.goto(url);
  // site.js points the frame at the game once it finds the build.
  await page.waitForFunction(() => document.querySelector(".stage iframe")?.getAttribute("src"));
  await page.waitForFunction(() => document.querySelector(".stage iframe").contentDocument?.readyState === "complete");
  return { context, page, errors };
}

async function checkPage(browser, base, game, language, wantGame) {
  const url = `${base}${language.prefix}${game}.html`;
  const failures = [];
  const fail = (when, wrong) => wrong.forEach((w) => failures.push(`${language.prefix}${game}.html, ${when}: ${w}`));

  for (const [name, viewport, turned, turnedName] of [
    ["portrait", PORTRAIT, LANDSCAPE, "turned to landscape"],
    ["landscape", LANDSCAPE, PORTRAIT, "turned to portrait"],
  ]) {
    const { context, page, errors } = await open(browser, url, viewport);
    try {
      fail(name, fitted(await measure(page), viewport));
      if (wantGame) fail(name, await canvasFollows(page));

      await page.setViewportSize(turned);
      fail(turnedName, fitted(await measure(page), turned));
      if (wantGame) fail(turnedName, await canvasFollows(page));
      // Turned back, which also scrolls the stage below the header for the
      // finger on its button.
      await page.setViewportSize(viewport);
      fail(`${name}, turned back`, fitted(await measure(page), viewport));

      // Fullscreen: a finger on the button under the stage, and the stage
      // fills the screen with its exit button; the game's own fullscreen
      // inside it keeps the screen turned; the exit button comes back.
      const enter = page.locator(".stage + .keys .stage-fullscreen-enter");
      const leave = page.locator(".stage .stage-fullscreen-exit");
      if ((await enter.count()) !== 1 || (await leave.count()) !== 1) {
        fail(name, [`${await enter.count()} enter and ${await leave.count()} exit buttons, not one of each`]);
      } else {
        const text = (await enter.innerText()).trim();
        if (text !== language.enter) fail(name, [`the button under the stage reads ${text}, not ${language.enter}`]);
        if (await leave.isVisible()) fail(name, ["the exit button shows outside fullscreen"]);
        const at = await enter.boundingBox();
        if (!at || at.x < -SLACK || at.x + at.width > viewport.width + SLACK) {
          fail(name, [`the button under the stage is at ${JSON.stringify(at)}`]);
        }
        await enter.tap();
        await page.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 10000 }).catch(() => {});
        const full = await measure(page);
        // A phone turns to landscape for the game, as for a video.
        const entering = await orientationCalls(page);
        if (entering.join(",") !== "lock landscape") {
          fail(`${name}, fullscreen`, [`the orientation calls were [${entering}], not one lock to landscape`]);
        }
        if (!full.fullscreen) {
          fail(`${name}, fullscreen`, [`the stage did not go fullscreen: ${errors.join("; ")}`]);
        } else {
          const s = full.stage;
          if (Math.abs(s.left) > SLACK || Math.abs(s.top) > SLACK ||
              Math.abs(s.width - full.inner.width) > SLACK || Math.abs(s.height - full.inner.height) > SLACK) {
            fail(`${name}, fullscreen`, [`the stage is ${JSON.stringify(s)} on a ${JSON.stringify(full.inner)} screen`]);
          }
          if (Math.abs(full.frame.width - full.inner.width) > 2 || Math.abs(full.frame.height - full.inner.height) > 2) {
            fail(`${name}, fullscreen`, [`the frame's page is ${JSON.stringify(full.frame)}`]);
          }
          if (wantGame) fail(`${name}, fullscreen`, await canvasFollows(page));
          if (!(await leave.isVisible())) fail(`${name}, fullscreen`, ["no exit button on the screen"]);
          if ((await leave.getAttribute("aria-label")) !== language.leave) {
            fail(`${name}, fullscreen`, [`the exit button reads ${await leave.getAttribute("aria-label")}`]);
          }
          fail(`${name}, the game's own fullscreen`, await gameFullscreen(page));

          await leave.tap();
          await page.waitForFunction(() => document.fullscreenElement === null, null, { timeout: 10000 }).catch(() => {});
          const back = await measure(page);
          const leaving = await orientationCalls(page);
          if (leaving.join(",") !== "lock landscape,unlock") {
            fail(`${name}, after fullscreen`, [`the orientation calls were [${leaving}], not a lock then an unlock`]);
          }
          if (back.fullscreen) fail(`${name}, after fullscreen`, ["the exit button did not leave fullscreen"]);
          else fail(`${name}, after fullscreen`, fitted(back, viewport));
          if (await leave.isVisible()) fail(`${name}, after fullscreen`, ["the exit button still shows"]);
          if (wantGame) fail(`${name}, after fullscreen`, await canvasFollows(page));
        }
      }
      fail(name, errors.map((e) => `page error: ${e}`));
    } finally {
      await context.close();
    }
  }
  return failures;
}

/// Two of the page's animation frames, after which events a change queued
/// have been sent.
const frames = (page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

/// The game inside the fullscreen stage goes fullscreen itself, as the
/// platformer's HUD button does: this page's fullscreen element is then the
/// frame, which is still the stage's session, so the screen stays turned;
/// and when the game leaves, the stage is the screen again.
async function gameFullscreen(page) {
  const wrong = [];
  const game = await (await page.$(".stage iframe")).contentFrame();
  await game.evaluate(() => {
    addEventListener("pointerup", () => {
      document.documentElement.requestFullscreen().catch((error) => console.log(`game fullscreen refused: ${error}`));
    }, { once: true, capture: true });
  });
  const inner = await page.evaluate(() => [innerWidth, innerHeight]);
  await page.touchscreen.tap(inner[0] / 2, inner[1] / 2);
  const inGame = await page
    .waitForFunction(() => document.fullscreenElement?.tagName === "IFRAME", null, { timeout: 10000 })
    .then(() => true, () => false);
  if (!inGame) return ["the game's own fullscreen did not take the screen"];
  // The fullscreen element changes before the change's events are sent, a
  // frame later.
  await frames(page);
  let calls = await orientationCalls(page);
  if (calls.join(",") !== "lock landscape") wrong.push(`with the game fullscreen, the orientation calls were [${calls}]`);

  await game.evaluate(() => document.exitFullscreen());
  const back = await page
    .waitForFunction(() => document.fullscreenElement === document.querySelector(".stage"), null, { timeout: 10000 })
    .then(() => true, () => false);
  if (!back) {
    wrong.push(`the game left its fullscreen and the stage is not the screen: ${await page.evaluate(() => document.fullscreenElement?.tagName ?? null)}`);
  }
  await frames(page);
  calls = await orientationCalls(page);
  if (calls.join(",") !== "lock landscape") wrong.push(`the game left its fullscreen, and the orientation calls were [${calls}]`);
  if (!(await page.locator(".stage.is-fullscreen").count())) wrong.push("the stage is fullscreen again but not marked so");
  return wrong;
}

/// A short desktop window: the box keeps a usable size, 320px wide or the
/// column's width if that is narrower, rather than shrinking to a speck.
async function checkShortWindow(browser, base) {
  const failures = [];
  const viewport = { width: 1280, height: 200 };
  const context = await browser.newContext({ viewport });
  const page = await context.newPage();
  try {
    await page.goto(`${base}courtyard.html`);
    await page.waitForFunction(() => document.querySelector(".stage iframe")?.getAttribute("src"));
    const m = await measure(page);
    const floor = Math.min(320, m.column.width);
    if (m.stage.width < floor - SLACK) {
      failures.push(`courtyard.html at 1280x200: the stage is ${m.stage.width}px wide, under ${floor}px`);
    }
    if (Math.abs(m.stage.width / m.stage.height - 16 / 9) > 0.01) {
      failures.push(`courtyard.html at 1280x200: the stage is ${m.stage.width}x${m.stage.height}, not 16:9`);
    }
    if (m.scrollWidth > m.inner.width) failures.push(`courtyard.html at 1280x200: the page scrolls sideways`);
  } finally {
    await context.close();
  }
  return failures;
}

/// An iPhone's Safari: no element fullscreen, so no button, and the box
/// still fits.
async function checkNoFullscreen(browser, base) {
  const failures = [];
  const hide = () => {
    for (const name of ["requestFullscreen", "webkitRequestFullscreen"]) {
      delete Element.prototype[name];
    }
    for (const name of ["fullscreenEnabled", "webkitFullscreenEnabled"]) {
      Object.defineProperty(Document.prototype, name, { get: () => false, configurable: true });
    }
  };
  const { context, page } = await open(browser, `${base}courtyard.html`, PORTRAIT, hide);
  try {
    if ((await page.locator(".stage-fullscreen-enter, .stage-fullscreen-exit").count()) !== 0) {
      failures.push("courtyard.html without element fullscreen: a fullscreen button is there");
    }
    fitted(await measure(page), PORTRAIT).forEach((w) =>
      failures.push(`courtyard.html without element fullscreen: ${w}`));
  } finally {
    await context.close();
  }
  return failures;
}

const { site: given, game: wantGame, games } = options();
const site = given ?? assembleWithStubs();
const server = await serve(site);
const browser = await playwright().chromium.launch();
const failures = [];
try {
  for (const language of LANGUAGES) {
    for (const game of games) {
      const found = await checkPage(browser, server.url, game, language, wantGame);
      console.log(`${language.prefix}${game}.html: ${found.length === 0 ? "ok" : `${found.length} wrong`}`);
      failures.push(...found);
    }
  }
  failures.push(...(await checkNoFullscreen(browser, server.url)));
  failures.push(...(await checkShortWindow(browser, server.url)));
} finally {
  await browser.close();
  server.close();
  if (!given) rmSync(dirname(site), { recursive: true, force: true });
}

if (failures.length > 0) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log("every game page fits a phone, portrait and landscape, and goes fullscreen");
