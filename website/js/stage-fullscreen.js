// A game's stage on the whole screen: a "Fullscreen" button on the line
// under the stage puts the stage (the game's frame and an exit button) on
// the screen, and the exit button, shown only then, takes it back.
//
// Not offered where a page cannot make an element fullscreen: an iPhone's
// Safari has none, and there the box that fits the screen (css/site.css,
// `.stage`) is what the player gets. A stage is offered fullscreen once
// js/site.js has found its game and pointed the frame at it
// (`is-playing`, the `stageplaying` event).
(function () {
  var spanish = document.documentElement.lang === "es";
  var labels = spanish
    ? { enter: "Pantalla completa", leave: "Salir de pantalla completa" }
    : { enter: "Fullscreen", leave: "Exit fullscreen" };
  // Four corners pointing out, or in.
  var ENTER_ICON = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5";
  var LEAVE_ICON = "M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5";

  var stages = document.querySelectorAll("[data-demo]");
  for (var i = 0; i < stages.length; i++) {
    watch(stages[i]);
  }

  function watch(stage) {
    if (stage.classList.contains("is-playing")) {
      mount(stage);
      return;
    }
    stage.addEventListener("stageplaying", function once() {
      stage.removeEventListener("stageplaying", once);
      mount(stage);
    });
  }

  function icon(path) {
    return (
      '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">' +
      '<path d="' + path + '"/></svg>'
    );
  }

  function current() {
    return document.fullscreenElement || document.webkitFullscreenElement || null;
  }

  function mount(stage) {
    var frame = stage.querySelector("iframe");
    var request = stage.requestFullscreen || stage.webkitRequestFullscreen;
    var exit = document.exitFullscreen || document.webkitExitFullscreen;
    var enabled = document.fullscreenEnabled || document.webkitFullscreenEnabled;
    if (!frame || !request || !exit || !enabled) {
      return;
    }

    // Out of the game's way, on the line under the stage (or after it).
    var enter = document.createElement("button");
    enter.type = "button";
    enter.className = "stage-fullscreen-enter";
    enter.innerHTML = icon(ENTER_ICON) + "<span></span>";
    enter.lastChild.textContent = labels.enter;
    var line = stage.nextElementSibling;
    if (line && line.classList.contains("keys")) {
      line.insertBefore(enter, line.firstChild);
    } else {
      stage.parentNode.insertBefore(enter, stage.nextSibling);
    }

    // Inside the stage, so it is on the screen with it; shown only then.
    var leave = document.createElement("button");
    leave.type = "button";
    leave.className = "stage-fullscreen-exit";
    leave.innerHTML = icon(LEAVE_ICON);
    leave.setAttribute("aria-label", labels.leave);
    leave.title = labels.leave;
    stage.appendChild(leave);

    function settle(result, what) {
      if (result && typeof result.catch === "function") {
        result.catch(function (error) {
          console.warn("the game could not " + what + " fullscreen: " + error);
        });
      }
    }

    // Safari and Firefox on a Mac do not focus a button on a click, so
    // whether a button started the change is remembered, not read from the
    // focus.
    var fromButton = false;
    enter.addEventListener("click", function () {
      fromButton = true;
      settle(request.call(stage), "enter");
    });
    leave.addEventListener("click", function () {
      fromButton = true;
      settle(exit.call(document), "leave");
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

    function changed(event) {
      var element = current();
      var on = element === stage;
      stage.classList.toggle("is-fullscreen", on);
      // The game's own fullscreen (its canvas, inside the frame) makes the
      // frame this page's fullscreen element: still the stage's session.
      orient(element !== null && stage.contains(element));
      // The keys go back to the game, not to a button, where Space would
      // press it again.
      var active = document.activeElement;
      var restored = event && event.type === "pageshow";
      if (!restored && (fromButton || active === enter || active === leave || active === document.body)) {
        frame.focus();
        try {
          if (frame.contentWindow) frame.contentWindow.focus();
        } catch (e) {
          /* another origin, or a browser that refuses the focus */
        }
      }
      fromButton = false;
    }
    document.addEventListener("fullscreenchange", changed);
    document.addEventListener("webkitfullscreenchange", changed);
    // A page restored from the back/forward cache may have left fullscreen
    // while it was away.
    window.addEventListener("pageshow", changed);
    stage.classList.toggle("is-fullscreen", current() === stage);
  }
})();
