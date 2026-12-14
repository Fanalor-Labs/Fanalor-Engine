### Added
- **`UiControls::takes_press_at`** says whether a press at a point would
  be the controls': on a usable control, or anywhere while a dropdown's
  list is open or a text field is typed in (decision 170a).

### Fixed
- **A finger on a touch zone no longer presses the UI.** The UI pointer
  followed the first finger by id wherever it went down, so a thumb on
  a virtual stick slid onto a button pressed it, and hovered every
  button it crossed. A finger is now the UI's or a zone's for its life,
  decided where it went down: on a control (or anywhere while a
  dropdown's list is open or a text field is typed in, so a tap off a
  name field still ends the typing) it is the UI's even over a zone, and
  steers nothing; in a
  bound zone it is the zone's and never hovers, presses or releases a
  control; in neither it is the pointer as before. The pointer is the
  first finger down that no zone has, so a second finger taps a button
  once while the stick is held. Native, web and headless runs alike
  (decision 170a, "The UI pointer is a finger no zone has").
