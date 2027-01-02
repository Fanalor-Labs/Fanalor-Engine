// The courtyard (games/courtyard) played by a finger in a browser: its
// web build, as `cargo xtask dist --web` ships it, opened on a touch
// screen on WebGPU and on WebGL2. A thumb on the stick — the bottom-left
// corner, `Touch(BottomLeft, Up)` in its default.input.ron — slid up past
// the stick's radius (540 / 12 = 45 pixels) and held walks the player
// forward, away from the camera, into the first gem 2 m ahead: the game
// logs "courtyard: gem taken", and no tag. Its lift starts the sound: the
// page's AudioContext is running after it. Then a finger on the tag button
// low in the right half, `Touch(Area(left: 75, top: 55, width: 20,
// height: 35), Hold)` — 720..912 × 297..486 on this 960 × 540 page — tags
// once: alone, the tag misses, and the game logs that (stage 171).
//
//   node crates/fanalor-player/web/test/courtyard-touch.mjs [--skip-build] [--out DIR]
//
// The fingers are Chromium's own touch input (DevTools'
// Input.dispatchTouchEvent), which reaches the canvas as pointer events of
// type "touch", as a phone's does. Builds into DIR (default:
// target/web-courtyard, courtyard.mjs's build, which CI reuses with
// --skip-build). See harness.mjs for what it needs installed.
//
// Sound: the HTML standard lets a page start audio only in an event that
// activates it — a key down, a mouse button down, a touch's or a pen's
// pointer *up* (`touchend`), never a touch's pointer down. Safari keeps
// to that; headless Chromium also lets a touch's pointer down through, so
// the page's `AudioContext.resume` is held to the standard's list here
// (`initScript`): a resume asked outside it is refused and the context
// stays suspended, as on a phone, and the engine must have asked inside
// one.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-courtyard");
const site = build({ out, manifest: "games/courtyard/build.ron", skipBuild });

/// What the game logs when its player takes a gem (`src/gems.rs`), and
/// when a tag of the player alone misses (`src/tag.rs`).
const GEM_TAKEN = "courtyard: gem taken";
const TAG_MISSES = /courtyard: .*'s tag \d+ misses/;
/// How long, at most, the thumb holds the stick, and the finger waits for
/// its tag: SwiftShader draws a few frames a second, and the game's steps
/// keep to the frames.
const WALK_MS = 30_000;
const TAG_MS = 15_000;
/// How long after the tag's finger lifts no second tag may be logged: past
/// the tag's 1.5 s cooldown, so a tag held on would have fired again.
const AFTER_TAG_MS = 2_000;

/// Every `AudioContext.resume` the page asks for, granted only inside an
/// event the HTML standard lets activate a page; the contexts asked about.
/// A context reads `suspended` until a resume of it is granted, as in a
/// browser keeping to the standard — Chromium would start it itself once
/// a source plays after any activation, and say `running`.
function holdAudioToTheStandard() {
  window.__fanalorResumes = [];
  window.__fanalorContexts = new Set();
  const started = new WeakSet();
  const state = Object.getOwnPropertyDescriptor(BaseAudioContext.prototype, "state");
  Object.defineProperty(BaseAudioContext.prototype, "state", {
    configurable: true,
    get() {
      return started.has(this) ? state.get.call(this) : "suspended";
    },
  });
  const activates = (event) => !!event && (
    (event.type === "keydown" && event.key !== "Escape")
    || event.type === "mousedown"
    || (event.type === "pointerdown" && event.pointerType === "mouse")
    || (event.type === "pointerup" && event.pointerType !== "mouse")
    || event.type === "touchend");
  const resume = AudioContext.prototype.resume;
  AudioContext.prototype.resume = function () {
    const event = window.event;
    const granted = activates(event);
    window.__fanalorContexts.add(this);
    const during = event ? `${event.type}${event.pointerType ? `(${event.pointerType})` : ""}` : "no event";
    window.__fanalorResumes.push(`${during}: ${granted ? "granted" : "refused"}`);
    if (!granted) return Promise.resolve();
    started.add(this);
    return resume.call(this);
  };
}

// The minimap's clear colour ringing the yard (courtyard.mjs): the game is
// running once it is on screen.
const colours = { border: [71, 78, 90] };

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "courtyard-touch",
    paced: true,
    pageOptions: { hasTouch: true, isMobile: false },
    initScript: holdAudioToTheStandard,
    check: async (page, _backend, consoleLines) => {
      const first = await waitFor(page, colours, (f) => f.border.count > 5_000);
      if (!first.ok) return `the courtyard was not drawn: ${JSON.stringify(first.found)}`;
      if (consoleLines.some((line) => line.includes(GEM_TAKEN))) {
        return "a gem was taken before the thumb walked";
      }

      const cdp = await page.context().newCDPSession(page);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points });
      const tags = () => consoleLines.filter((line) => TAG_MISSES.test(line)).length;
      const audio = () => page.evaluate(() => ({
        states: [...window.__fanalorContexts].map((context) => context.state),
        resumes: window.__fanalorResumes,
      }));

      // A thumb down in the stick's corner, slid up 60 pixels, held —
      // moved a pixel now and then to keep the finger alive — until the
      // gem is taken.
      const thumb = { x: 150, y: 440, id: 1 };
      await touch("touchStart", [thumb]);
      for (let y = 440; y >= 380; y -= 10) {
        await touch("touchMove", [{ ...thumb, y }]);
        await page.waitForTimeout(20);
      }
      const walkStart = Date.now();
      let taken = false;
      for (let i = 0; Date.now() - walkStart < WALK_MS; i++) {
        if (consoleLines.some((line) => line.includes(GEM_TAKEN))) {
          taken = true;
          break;
        }
        await touch("touchMove", [{ ...thumb, y: 380 - (i % 2) }]);
        await page.waitForTimeout(100);
      }
      await touch("touchEnd", []);
      console.log(`walked into the gem in ${Date.now() - walkStart} ms: ${taken}`);
      if (!taken) return `the thumb did not walk the player into the gem in ${WALK_MS} ms`;
      if (tags() !== 0) return `the walk tagged ${tags()} time(s)`;

      // The thumb's lift was the page's first activation: the sound runs.
      await page.waitForTimeout(500);
      const sound = await audio();
      console.log(`audio: ${JSON.stringify(sound)}`);
      if (sound.states.length === 0) return "the page made no AudioContext";
      // A phone's browser needs the ask inside an activation.
      if (!sound.resumes.some((resume) => resume.endsWith("granted"))) {
        return `the engine asked for the sound only outside an activation: ${sound.resumes.join("; ")}`;
      }
      if (!sound.states.every((state) => state === "running")) {
        return `the sound did not start on the thumb's lift: ${sound.states.join(", ")}`;
      }

      // A finger on the tag button, held until its tag is logged, lifted:
      // one tag, and none after.
      await touch("touchStart", [{ x: 816, y: 391, id: 2 }]);
      const deadline = Date.now() + TAG_MS;
      while (tags() === 0 && Date.now() < deadline) await page.waitForTimeout(50);
      await touch("touchEnd", []);
      if (tags() === 0) return `the tag button did not tag in ${TAG_MS} ms`;
      await page.waitForTimeout(AFTER_TAG_MS);
      if (tags() !== 1) return `the tag button tagged ${tags()} times, not once`;
      return null;
    },
  });
} finally {
  server.close();
}
