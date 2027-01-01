//! What `cargo xtask dist` will do, decided before anything is built: the
//! game's native, web or Android build, and its dedicated server beside either.
//!
//! Planned whole first so a manifest that cannot ship fails before the
//! first (long) `dist` build, and so the choice of builds is testable
//! without running cargo.

use std::path::Path;

use crate::cli::android::{self, AndroidPlan, Machine};
use crate::cli::dist::{self, Plan};
use crate::cli::server::{self, ServerPlan};
use crate::cli::web::{self, WebPlan};

/// What a game is packaged for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Platform {
    /// The machine the build runs on.
    #[default]
    Native,
    /// A browser (`--web`).
    Web,
    /// A phone (`--android`), or the emulator (`--android-emulator`).
    Android(Machine),
}

/// The game's own build: a native folder, a web one, or an APK.
#[derive(Debug, PartialEq)]
pub enum Build {
    /// `dist::run`: the executable beside its assets.
    Native,
    /// `web::run`: the page, the wasm and the pack.
    Web(WebPlan),
    /// `android::run`: the APK.
    Android(AndroidPlan),
}

/// Everything one `dist` writes.
#[derive(Debug, PartialEq)]
pub struct Packaging {
    /// The manifest read and the native layout the others start from.
    pub plan: Plan,
    /// The game's build.
    pub build: Build,
    /// The game's dedicated server, if its manifest names one — natively,
    /// whichever the game's build is.
    pub server: Option<ServerPlan>,
}

/// Plans the build the manifest at `manifest` describes, under `out`, for
/// `platform`.
pub fn plan(manifest: &Path, out: &Path, platform: Platform) -> Result<Packaging, String> {
    let plan = dist::plan(manifest, out)?;
    let build = match platform {
        Platform::Native => Build::Native,
        Platform::Web => Build::Web(web::plan(&plan, out)),
        Platform::Android(machine) => Build::Android(android::plan(&plan, machine, manifest, out)?),
    };
    let server = server::plan(&plan, out);
    Ok(Packaging {
        plan,
        build,
        server,
    })
}

impl Packaging {
    /// Builds and writes everything planned: the game, then its server.
    pub fn run(&self, workspace: &Path) -> Result<(), String> {
        match &self.build {
            Build::Native => dist::run(&self.plan, workspace)?,
            Build::Web(web) => web::run(&self.plan, web, workspace)?,
            Build::Android(android) => android::run(&self.plan, android, workspace)?,
        }
        match &self.server {
            Some(server) => server::run(&self.plan, server, workspace),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn courtyard(platform: Platform) -> Packaging {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        plan(
            &workspace.join("games/courtyard/build.ron"),
            Path::new("out"),
            platform,
        )
        .expect("the courtyard's build.ron plans")
    }

    #[test]
    fn a_web_build_ships_the_game_s_wasm_and_its_native_server() {
        let packaging = courtyard(Platform::Web);
        let Build::Web(web) = &packaging.build else {
            panic!("a web build: {:?}", packaging.build);
        };
        assert_eq!(web.folder, Path::new("out").join("Courtyard-web"));
        assert_eq!(
            web.cargo_args,
            ["--package", "courtyard", "--bin", "courtyard"]
        );
        assert_eq!(web.wasm, PathBuf::from("courtyard.wasm"));

        let server = packaging
            .server
            .expect("the browsers' players need a server");
        assert_eq!(server.folder, Path::new("out").join("Courtyard-server"));
        assert_eq!(
            server.cargo_args,
            ["--package", "courtyard", "--bin", "courtyard-server"]
        );
    }

    #[test]
    fn a_native_build_ships_the_same_server() {
        let native = courtyard(Platform::Native);
        assert_eq!(native.build, Build::Native);
        assert_eq!(native.server, courtyard(Platform::Web).server);
    }

    #[test]
    fn a_manifest_that_cannot_ship_fails_before_anything_is_planned() {
        let missing = Path::new("no/such/build.ron");
        for platform in [
            Platform::Native,
            Platform::Web,
            Platform::Android(Machine::Phone),
            Platform::Android(Machine::Emulator),
        ] {
            assert!(plan(missing, Path::new("out"), platform).is_err());
        }
    }
}
