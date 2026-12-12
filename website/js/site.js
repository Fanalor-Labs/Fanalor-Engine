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
          // The game is in the frame: js/stage-fullscreen.js offers its
          // fullscreen from here.
          stage.classList.add("is-playing");
          stage.dispatchEvent(new CustomEvent("stageplaying"));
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
})();
