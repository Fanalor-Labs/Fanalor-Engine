# 7. Export

A build is described by its `build.ron`: the game's name, its first scene,
its window, its asset folder, and the game crate when it has code. The
game made in chapter 3 has its own, `games/my-game/build.ron`.

## Native

```sh
cargo xtask dist --manifest games/my-game/build.ron
```

`dist/My Game/` holds the binary, `build.ron` and the assets: zip it and
ship it. The binary is built with the `dist` profile — release with fat
LTO and one codegen unit, smaller and faster than `--release` for a link
of a few minutes — so run `cargo run --release` while you work and `dist`
when you ship. On Windows the binary opens no console, and the log goes
to `log.txt` beside it.

## The web

<!-- ci -->
```sh
cargo xtask dist --web --manifest games/my-game/build.ron --out target/guide-dist
test -f "target/guide-dist/My Game-web/index.html"
test -f "target/guide-dist/My Game-web/game_bg.wasm"
test -f "target/guide-dist/My Game-web/game.pak"
```

`My Game-web/` is four files — the page, the JavaScript glue, the wasm and
the game's pack — that any static server hosts. Try it locally:

```sh
cd "target/guide-dist/My Game-web"
python3 -m http.server 8000      # then open http://localhost:8000
```

It runs on WebGPU where the browser has it and WebGL2 everywhere else;
keys, pads, touch and sound all work. Upload the folder to itch.io, GitHub
Pages or any host, and the game is shipped.

If the browser takes the GPU away mid-game on WebGPU — a driver reset,
or Chromium when it cannot share the canvas — the game stops drawing
rather than crashing: the page's status line says "the GPU stopped;
reload the page", and a reload brings it back. (A lost WebGL2 context is
not handled yet.) A native game logs the loss once; its window shows
nothing new, and the game behind it goes on at 60 frames a second until
it is closed.

The 3D game of chapter 3 packages the same way, natively and for the web:

<!-- ci -->
```sh
cargo xtask dist --web --manifest games/my-3d-game/build.ron --out target/guide-dist
test -f "target/guide-dist/My 3D Game-web/game_bg.wasm"
test -f "target/guide-dist/My 3D Game-web/game.pak"
```

## Android

```sh
cargo xtask dist --android --manifest games/my-game/build.ron
adb install -r "dist/My Game-android/My Game.apk"
```

One APK for 64-bit phones with Android 9 or newer, signed with a debug key
so it installs on your own. It needs the Android SDK and NDK, and says how
to install what is missing; the setup, the game's icon, id and orientation,
and signing with your own key are in [ANDROID.md](../ANDROID.md).

## A dedicated server

A networked game whose `build.ron` names its dedicated server — `game:
(package: "courtyard", server: "courtyard-server")` — ships the server
too, built with the same profile into `dist/<name>-server/` beside the
game's folder with its own copy of the assets, natively and with `--web`
or `--android` alike: a browser cannot host, so a web build's players join a
server like that one over WebSocket (chapter 8, *Trying it*).
