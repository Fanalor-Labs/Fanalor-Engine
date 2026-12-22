### Added
- **Browse… in Fanalor Hub**: every folder the Hub asks for — where to
  make a new project, an existing project to add, an engine checkout —
  has a button that opens the system's folder dialog. Typing or pasting
  a folder still works. On Linux the dialog is the desktop's file chooser
  portal, or `zenity`; with neither, the Hub says so under the field.

### Fixed
- **Fanalor Hub takes a game's name as you write it**: "New project"
  refused `Feudo` (package names only) and said so only at Create. The
  name is now the game's title, in your own words (`Feudo`, `Mi Juego`),
  and the package name is made from it and shown under the field
  (`package: feudo`); a name that cannot make one says why there, and
  Create waits until it can.
- **Fanalor Hub explains the engine checkout**: "A local engine checkout
  (engine work)" is now under an Advanced fold in "New project", with a
  line saying it is for changing the engine itself — the project builds
  against the engine's source on this machine instead of a released
  version — and that a game leaves it off.
