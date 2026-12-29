//! The whole screen for the game: the system's bars hidden while it plays,
//! back for a moment when the player slides in from an edge.
//!
//! No theme hides the navigation bar and the native API has no call for it:
//! it is a flag of the window's own view, set on the thread that owns it.

use jni::refs::Global;
use winit::platform::android::activity::AndroidApp;

jni::bind_java_type! {
    View => "android.view.View",
    methods {
        fn set_system_ui_visibility(flags: i32),
    }
}
jni::bind_java_type! {
    Window => "android.view.Window",
    type_map {
        View => "android.view.View",
    },
    methods {
        fn get_decor_view() -> View,
    }
}
jni::bind_java_type! {
    Activity => "android.app.Activity",
    type_map {
        Window => "android.view.Window",
    },
    methods {
        fn get_window() -> Window,
    }
}

/// `View`'s flags: `FULLSCREEN` and `HIDE_NAVIGATION`, the layout already
/// the size it has without them (`LAYOUT_STABLE`, `LAYOUT_HIDE_NAVIGATION`,
/// `LAYOUT_FULLSCREEN`), and `IMMERSIVE_STICKY`, or the first touch would
/// bring the bars back for good.
const WHOLE_SCREEN: i32 = 0x4 | 0x2 | 0x100 | 0x200 | 0x400 | 0x1000;

/// Hides the system's bars. Asked each time the app has the player's
/// attention: the system brings them back with its own windows.
pub(crate) fn fill_screen(app: &AndroidApp) {
    let of = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        // SAFETY: the process's one Java machine, which `android-activity`
        // got from the system and outlives every thread of the app.
        let jvm = unsafe { jni::JavaVM::from_raw(of.vm_as_ptr().cast()) };
        let hidden = jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
            let activity: jni::sys::jobject = of.activity_as_ptr().cast();
            if activity.is_null() {
                return Ok(());
            }
            // SAFETY: a global reference to the activity, valid until
            // `onDestroy`, which runs on this same thread.
            let activity = unsafe { env.as_cast_raw::<Global<Activity>>(&activity)? };
            activity
                .get_window(env)?
                .get_decor_view(env)?
                .set_system_ui_visibility(env, WHOLE_SCREEN)
        });
        if let Err(e) = hidden {
            log::warn!("the system's bars could not be hidden: {e}");
        }
    }));
}
