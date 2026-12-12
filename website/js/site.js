// The sticky header's height, for the CSS that keeps a game's box between
// it and the bottom of the screen (`--header-h` in css/site.css). On a
// phone the header wraps, so its height is measured, not assumed.
(function () {
  var header = document.querySelector(".top");
  if (!header) {
    return;
  }
  var root = document.documentElement;
  function measure() {
    root.style.setProperty("--header-h", header.getBoundingClientRect().height + "px");
  }
  measure();
  if (typeof ResizeObserver === "function") {
    new ResizeObserver(measure).observe(header);
  } else {
    window.addEventListener("resize", measure);
  }
})();

// Show a note when a sample's web build is not beside the page.
// The Pages workflow copies those builds in; a checkout of the repo does not.
(function () {
  var spanish = document.documentElement.lang === "es";

  var stages = document.querySelectorAll("[data-demo]");
  for (var i = 0; i < stages.length; i++) {
    probe(stages[i]);
  }

  function probe(stage) {
    var base = stage.getAttribute("data-demo");
    var frame = stage.querySelector("iframe");
    var note = stage.querySelector(".demo-missing");
    if (!base || !frame || !note) {
      return;
    }
    // Point the frame at the build only once game.js is there, so a checkout
    // without the wasm export does not show the server's 404 inside the frame.
    var src = frame.getAttribute("data-src");
    frame.removeAttribute("src");
    fetch(base + "game.js", { method: "GET", cache: "force-cache" })
      .then(function (response) {
        if (!response.ok) {
          throw new Error("missing");
        }
        if (src) {
          frame.src = src;
          mountFocus(stage, frame);
          mountFullscreen(stage, frame);
        }
      })
      .catch(function () {
        frame.hidden = true;
        stage.classList.add("is-missing");
        note.hidden = false;
      });
  }

  function mountFocus(stage, frame) {
    var hint = document.createElement("div");
    hint.className = "stage-focus-hint";
    hint.textContent = spanish ? "Haz clic para jugar" : "Click to play";
    stage.appendChild(hint);

    function sync() {
      stage.classList.toggle("is-focused", document.activeElement === frame);
    }
    window.addEventListener("blur", sync);
    window.addEventListener("focus", sync);
    document.addEventListener("focusin", sync);
    document.addEventListener("focusout", sync);
    frame.addEventListener("focus", sync);
    frame.addEventListener("blur", sync);
    setInterval(sync, 400);

    frame.addEventListener("load", function () {
      try {
        if (frame.contentWindow) frame.contentWindow.focus();
      } catch (e) {
        /* another origin, or a browser that refuses the focus */
      }
      try {
        var inner = frame.contentWindow;
        if (!inner) return;
        var mark = function () {
          stage.classList.add("is-focused");
        };
        inner.addEventListener("pointerdown", mark);
        inner.addEventListener("focus", mark);
      } catch (e) {
        /* the frame's document is not ours to listen on */
      }
      sync();
    });
  }

  // A button that puts the stage, the game's frame and this button, on the
  // whole screen, and takes it back. Not shown where a page cannot make an
  // element fullscreen: an iPhone's Safari has no element fullscreen, and
  // there the box that fits the screen is what the player gets.
  function mountFullscreen(stage, frame) {
    var request = stage.requestFullscreen || stage.webkitRequestFullscreen;
    var exit = document.exitFullscreen || document.webkitExitFullscreen;
    var enabled = document.fullscreenEnabled || document.webkitFullscreenEnabled;
    if (!request || !exit || !enabled) {
      return;
    }
    var labels = spanish
      ? { enter: "Pantalla completa", leave: "Salir de pantalla completa" }
      : { enter: "Fullscreen", leave: "Exit fullscreen" };
    var button = document.createElement("button");
    button.type = "button";
    button.className = "stage-fullscreen";
    // Four corners pointing out, or in once fullscreen.
    button.innerHTML =
      '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">' +
      '<path class="enter" d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>' +
      '<path class="leave" d="M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5"/>' +
      "</svg>";
    stage.appendChild(button);

    function current() {
      return document.fullscreenElement || document.webkitFullscreenElement || null;
    }

    function settle(result, what) {
      if (result && typeof result.catch === "function") {
        result.catch(function (error) {
          console.warn("the game could not " + what + " fullscreen: " + error);
        });
      }
    }

    function sync() {
      var on = current() === stage;
      stage.classList.toggle("is-fullscreen", on);
      var label = on ? labels.leave : labels.enter;
      button.setAttribute("aria-label", label);
      button.title = label;
    }

    button.addEventListener("click", function () {
      if (current() === stage) {
        settle(exit.call(document), "leave");
      } else {
        settle(request.call(stage), "enter");
      }
    });

    // The four games are drawn for a landscape screen, so on a phone the
    // fullscreen game turns the screen to landscape, as a video player
    // does, and lets it go on the way out. A desktop or an iPhone refuses
    // the lock, which is expected and not worth a warning.
    var locked = false;
    function orient(on) {
      var orientation = window.screen && window.screen.orientation;
      if (!orientation) {
        return;
      }
      if (on && !locked && typeof orientation.lock === "function") {
        locked = true;
        try {
          var result = orientation.lock("landscape");
          if (result && typeof result.catch === "function") {
            result.catch(function (error) {
              console.debug("the screen keeps its orientation: " + error);
            });
          }
        } catch (error) {
          console.debug("the screen keeps its orientation: " + error);
        }
      } else if (!on && locked) {
        // Asked even after a refused lock: unlocking nothing is harmless.
        locked = false;
        if (typeof orientation.unlock === "function") {
          try {
            orientation.unlock();
          } catch (error) {
            console.debug("the screen orientation was not unlocked: " + error);
          }
        }
      }
    }

    function changed() {
      sync();
      orient(current() === stage);
      // The keys go back to the game, not to this button, where Space
      // would press it again.
      if (document.activeElement === button) {
        frame.focus();
        try {
          if (frame.contentWindow) frame.contentWindow.focus();
        } catch (e) {
          /* another origin, or a browser that refuses the focus */
        }
      }
    }
    document.addEventListener("fullscreenchange", changed);
    document.addEventListener("webkitfullscreenchange", changed);
    sync();
  }
})();
