// The actions a game reads with `tick.input.action("jump")`. Loaded from
// here by convention when the game names no other map; hot reloaded.
(
    version: 1,
    actions: {
        // On a touch screen: a thumb slid in the bottom-left corner walks,
        // a finger on a button low in the right half jumps — and does not
        // look, the button being the smaller zone. Not W or Up, which walk.
        "jump": (bindings: [Key(Space), Pad(South), Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)]),
        "move_left": (bindings: [Key(KeyA), Key(ArrowLeft), Pad(DPadLeft), PadAxis(LeftStickX, Negative), Touch(BottomLeft, Left)]),
        "move_right": (bindings: [Key(KeyD), Key(ArrowRight), Pad(DPadRight), PadAxis(LeftStickX, Positive), Touch(BottomLeft, Right)]),
        // Forward and back, where the camera looks; on a touch screen the
        // bottom-left thumb slid up and down.
        "move_up": (bindings: [Key(KeyW), Key(ArrowUp), Pad(DPadUp), PadAxis(LeftStickY, Positive), Touch(BottomLeft, Up)]),
        "move_down": (bindings: [Key(KeyS), Key(ArrowDown), Pad(DPadDown), PadAxis(LeftStickY, Negative), Touch(BottomLeft, Down)]),
        // Turning the camera with the right stick, or on a touch screen a
        // finger dragged on the right half (a rate in the stick's unit: at
        // `scale` 1.0 a drag of the screen's height in a second is the
        // stick pushed fully). The actions the camera's `CameraFollow3D`
        // names, read by the camera itself every frame.
        "look_left": (bindings: [PadAxis(RightStickX, Negative), TouchDrag(zone: RightHalf, axis: X, direction: Negative, scale: 1.0)]),
        "look_right": (bindings: [PadAxis(RightStickX, Positive), TouchDrag(zone: RightHalf, axis: X, direction: Positive, scale: 1.0)]),
        "look_up": (bindings: [PadAxis(RightStickY, Positive), TouchDrag(zone: RightHalf, axis: Y, direction: Positive, scale: 1.0)]),
        "look_down": (bindings: [PadAxis(RightStickY, Negative), TouchDrag(zone: RightHalf, axis: Y, direction: Negative, scale: 1.0)]),
        // Turning it with the mouse's motion: read by the game, only while a
        // click holds the cursor. A rate in the stick's unit, `scale` the
        // sensitivity (500 counts a second turns at full speed). Y is up,
        // as the stick's; an inverted look swaps the directions.
        "mouse_look_left": (bindings: [MouseMotion(axis: X, direction: Negative, scale: 0.002)]),
        "mouse_look_right": (bindings: [MouseMotion(axis: X, direction: Positive, scale: 0.002)]),
        "mouse_look_up": (bindings: [MouseMotion(axis: Y, direction: Positive, scale: 0.002)]),
        "mouse_look_down": (bindings: [MouseMotion(axis: Y, direction: Negative, scale: 0.002)]),
        // Menu navigation: what `UiButton`s focus and press with. Accept is
        // not Space, which a game is likely to want for itself.
        "ui_up": (bindings: [Key(ArrowUp), Pad(DPadUp)]),
        "ui_down": (bindings: [Key(ArrowDown), Pad(DPadDown)]),
        "ui_left": (bindings: [Key(ArrowLeft), Pad(DPadLeft)]),
        "ui_right": (bindings: [Key(ArrowRight), Pad(DPadRight)]),
        "ui_accept": (bindings: [Key(Enter), Key(NumpadEnter), Pad(South)]),
        // Backing out of a menu, and opening one over the game — and
        // letting go of the cursor a click held for the look.
        "ui_cancel": (bindings: [Key(Escape), Pad(East)]),
        "pause": (bindings: [Key(Escape), Pad(Start)]),
    },
)
