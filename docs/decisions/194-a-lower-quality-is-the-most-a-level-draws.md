# A lower quality is the most a level draws (stage 194)

A project said how good its 3D looks and every player had that: a laptop's
too, and a phone's. Now the player picks **low, medium or high**, and it is
kept with their other options. The platform picks until they do: low on a
phone, medium in a browser, high on a computer.

- **High is the project's own settings**, to the bit: `default.render.ron`
  outside `quality`, as it always read. So a project that says nothing looks
  on a computer as it did, a file from before reads the same, and there is
  one place to say how good the game looks at its best.
- **Medium and low are each a most, a setting at a time** (`QualityLevels`),
  and what a file leaves out of one is the engine's for that level. What is
  drawn is the least of the level's and of what the level above draws
  (`RenderSettings::at`). A project with `msaa: 1` has none at low either,
  though the engine's low allowed 4; a low asking for more shadows than
  medium draws medium's, said in the console. Two rules a table of
  independent levels has to be written carefully for — a lower level never
  looks better nor costs more, and never more than the project asked — hold
  here whatever is written.
  - *Unity's quality levels* are each a whole set of settings, with one named
    as each platform's own. The platform's default is taken from there. Whole
    sets are not: each new setting would have to be written three times by
    every project, and one that lowered its shadows in one set would keep them
    in the others.
  - *Unreal's scalability* splits it into groups (shadows, post-processing,
    textures) of five levels each, sets of console variables with a device's
    profile over them. That suits a hundred settings; here there are
    six, and a group would hold one or two.
  - *Godot's overrides* are a setting with a platform's tag after it
    (`msaa_3d.mobile`), read at the start: nothing for a player to pick. That a
    project names only what it changes is taken from there.
- **What a level does not touch.** `radiance_size` costs nothing a frame, and
  changing it prepares the sky again; the renderer already picks it by the
  device. `light_units`, `physics_interpolation` and `ui_scaling` are how a
  game is made, not how good it looks. How far a sun's shadows go and how many
  cascades it has are its light's own, in the scene.
- **Ambient occlusion's default is on everywhere**, where
  [193](193-corners-darken-by-the-depth-drawn-first.md) had it off on phones
  and the web: the level says so now, so a browser whose player picks high has
  it. Two switches for one cost would have been one too many.
- **The level is `tick.graphics`**, as the HUD's size is `tick.ui`: the game's
  world is what it is at any level, so it is not a component; nothing in it is
  saved with a scene. The frame takes it after its last tick and before
  anything is drawn: one level a frame, whatever a hook does halfway. The
  renderer is handed each setting every frame, as before, and remakes what
  differs: pipelines and targets for the samples, the shadow map's array,
  the samplers. A game does not set these on the renderer: the next frame
  would put them back.
- **Decals left past a lower level's limit go at once**, the oldest first, as
  they do when the next is left. A higher level does not bring them back.
- **A phone's browser counts as a phone**: the page asks whether what points
  at it is a finger (`(pointer: coarse)`), which a laptop with a touch screen
  answers no to. Its name for itself is not read: tablets call themselves
  computers.
- **In the options file it is `quality: Some(Low)`**, written once picked.
  The file's version stays 2, as when the language came: a file without it
  reads, and 0.6 reads a file with it and passes over it — its next save
  leaves it out, so a player who goes back and forth picks again. A level
  this build does not know — a later version's, one typed wrong — is said and
  read as none picked, and so is a `fullscreen` it does not know, as a window:
  the word is lost, and not the rest of the file with it.
- **The row is hidden in a 2D game** — until a `Camera3D` has been in the world
  of the run, or as `OptionsConfig::quality` says. The engine's own 2D is the
  same at every level, and a row that does nothing is worse than none. It is a
  choice and not a slider, and says "Graphics: high" on itself, as the
  language's row does. **The panel is 524 points tall, where it was 620**: a
  phone on its side has 540 and its tabs and Back were off the screen. Its
  volumes scroll, as its controls did: eleven buses fit, where thirteen did.
- **In the editor** Stop puts the level back, as it does the HUD's size, and a
  hot reload keeps it. A material's or a scene's thumbnail waits until then:
  it is kept on disk, and would be kept as the lower level draws it.

## Measured

`fanalor-core`'s `app::quality` and `options::screen` tests, on lavapipe and on
llvmpipe's GL, and the web tests below:

- **On a computer nothing changed**: the samples' fourteen 3D scenes and the
  courtyard, 640 × 360, are the same to the bit as before this stage.
- **Each level is what the next frame's renderer draws by**: samples, the
  anisotropy, the shadow map's side and layers, the occlusion, read from the
  renderer itself after one frame.
- **Low, high, and again six times over**: each level's picture is the first
  one's to the bit, and what the program holds on the device is the same every
  time, kind by kind — 36 buffers, 22 textures, 21 bind groups and 28 render
  pipelines at low, 44, 26, 30 and 35 at high on Vulkan (two textures more at
  each on GL) — with a level a frame for eight frames in the middle too. Not
  one error of validation.
- **The courtyard's whole frame**, `courtyard_frame/headless`, 640 × 360 on a
  software rasterizer with no GPU at hand, the best of eight and of three runs
  on a machine others were using:

  | | four threads | one thread |
  |---|---|---|
  | high | 57.3 ms | 142.7 ms |
  | medium | 43.0 ms, −25 % | 124.2 ms, −13 % |
  | low | 21.2 ms, −63 % | 64.8 ms, −55 % |

  The courtyard has no lamp that casts, so medium's gain is the occlusion's. A
  software rasterizer pays for each sample as a GPU does not: the shares on a
  phone are to be measured there.
- **In a browser**, WebGPU and WebGL2, `quality3d.mjs`: a computer's page says
  medium and a phone's low, and each is drawn so. By hand, the courtyard with a
  key that changes the level, nine changes on each: no error logged.
- The player's wasm grows by 31 169 bytes gzipped (7 032 902, 181 076 under its
  budget).

## Not yet

- The distance and number of a sun's cascades, how many lights and particles
  are drawn, how far the camera sees, and drawing 3D at a part of the window's
  size, which is what a phone gains most from.
- A level chosen by measuring the device.
- A row for each setting, for players who want to choose.
