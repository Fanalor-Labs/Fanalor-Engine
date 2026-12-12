//! How many physical pixels a UI point is on the game's screen: the
//! scale factor, shrunk on a small screen by the project's
//! [`UiScaling`] — the one number the HUD is laid out, drawn,
//! rasterized and hit-tested at.

use std::path::Path;

use fanalor_scene::UiScaling;

use super::draw::render_settings::{read_ui_scaling, DEFAULT_RENDER_SETTINGS};
use super::App;

impl App {
    /// Sets how the UI shrinks on a small screen. A project sets it with
    /// `ui_scaling` in `default.render.ron`, read when the window opens
    /// and again when the file changes: a file that names the field wins,
    /// with a warning when it differs from what this set; one that does
    /// not leaves this. Settings [`UiScaling::check`] refuses are said and
    /// drawn as `pixels_per_point` takes them: a floor that is no share at
    /// the default one.
    pub fn set_ui_scaling(&mut self, scaling: UiScaling) {
        if let Err(why) = scaling.check() {
            log::warn!("set_ui_scaling: {why}");
        }
        self.ui_scaling = scaling;
        self.ui_scaling_from_code = Some(scaling);
    }

    /// How the UI shrinks on a small screen.
    pub fn ui_scaling(&self) -> UiScaling {
        self.ui_scaling
    }

    /// Reads `ui_scaling` from the render settings under `root`: the
    /// file's when it names the field — said when that replaces a choice
    /// made in code — else the code's, else the engine's default.
    pub(super) fn load_ui_scaling(&mut self, root: &Path) {
        let named = read_ui_scaling(root);
        if let (Some(file), Some(code)) = (named, self.ui_scaling_from_code) {
            if file != code {
                log::warn!(
                    "{DEFAULT_RENDER_SETTINGS} sets ui_scaling: {file:?}, replacing the \
                     {code:?} set from code"
                );
            }
        }
        self.ui_scaling = named.or(self.ui_scaling_from_code).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_it_else_code_else_the_default() {
        let root = fanalor_testkit::scratch_root();
        let mut app = App::default();
        app.load_ui_scaling(&root);
        assert_eq!(app.ui_scaling(), UiScaling::default());

        app.set_ui_scaling(UiScaling::OFF);
        app.load_ui_scaling(&root);
        assert_eq!(app.ui_scaling(), UiScaling::OFF, "no file: the code's");

        std::fs::write(
            root.join(DEFAULT_RENDER_SETTINGS),
            "(version: 1, ui_scaling: (shorter_side: 360))",
        )
        .expect("writes");
        app.load_ui_scaling(&root);
        assert_eq!(
            app.ui_scaling(),
            UiScaling {
                shorter_side: 360,
                ..UiScaling::default()
            }
        );

        std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 1)")
            .expect("writes");
        app.load_ui_scaling(&root);
        assert_eq!(app.ui_scaling(), UiScaling::OFF, "not named: the code's");
    }
}
