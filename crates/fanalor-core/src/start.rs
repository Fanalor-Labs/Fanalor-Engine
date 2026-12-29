//! Starting a game once its files can be read.
//!
//! Natively the asset root is a folder on disk and a game builds its `App`
//! the moment `main` runs. A browser has no disk: the game's files arrive as
//! one pack ([`fanalor_assets::pack`]) fetched beside the page, and nothing
//! may read a scene, a texture or an input map until it is mounted. A game
//! that wraps its start in [`when_assets_ready`] runs the same on both.
//!
//! A game's `main`, whole:
//!
//! ```no_run
//! fanalor_core::logging::init(false);
//! fanalor_core::when_assets_ready(|| {
//!     let app = fanalor_core::App::new(Default::default());
//!     // …load scenes, install ticks…
//!     app.run();
//!     Ok(())
//! });
//! ```
//!
//! On Android there is no `main`: the system loads the game's library and
//! calls into it, which [`android_main!`](crate::android_main) answers.

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(target_os = "android")]
pub(crate) use android::{app, fill_screen, folder_of, show_keyboard};
#[cfg(target_os = "android")]
#[doc(hidden)]
pub use android::{run_app, AndroidApp};
#[cfg(not(target_arch = "wasm32"))]
pub use native::when_assets_ready;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::status;
#[cfg(target_arch = "wasm32")]
pub use web::when_assets_ready;

/// Makes a game's library an Android app: what the system calls when the
/// app is opened runs `$start`, a `fn() -> Result<(), String>` that builds
/// the [`App`](crate::App) and runs it — the one its `main` hands to
/// [`when_assets_ready`].
///
/// Once, in the library, which is what `cargo xtask dist --android`
/// packages. Everywhere but on Android it is nothing.
///
/// ```
/// # // `fn main` here would be the test's own.
/// fanalor_core::android_main!(start);
///
/// /// The game, from its window to its first scene.
/// pub fn start() -> Result<(), String> {
///     let app = fanalor_core::App::new(Default::default());
///     // …load scenes, install ticks…
///     app.run();
///     Ok(())
/// }
/// # fn main() {}
/// ```
#[macro_export]
macro_rules! android_main {
    ($start:expr) => {
        /// What `android-activity` calls on the app's own thread.
        #[cfg(target_os = "android")]
        #[no_mangle]
        fn android_main(app: $crate::start::AndroidApp) {
            $crate::start::run_app(app, $start);
        }
    };
}
