//! The APK's `AndroidManifest.xml`, which `aapt2` compiles.

use super::settings::Orientation;

/// What the manifest says of the game.
#[derive(Debug)]
pub struct App<'a> {
    /// The application id.
    pub id: &'a str,
    /// The name under the icon.
    pub label: &'a str,
    /// How the window is held.
    pub orientation: Orientation,
    /// The version players read.
    pub version_name: &'a str,
    /// The version Android compares.
    pub version_code: u32,
    /// Whether the APK has an icon, as [`ICON`].
    pub icon: bool,
    /// The oldest API level it runs on.
    pub min_sdk: u32,
    /// The API level it was made for.
    pub target_sdk: u32,
    /// The library's name, without `lib` and `.so`.
    pub library: &'a str,
}

/// The icon's resource: `res/mipmap-xxxhdpi/icon.png`.
pub const ICON: &str = "@mipmap/icon";

/// What a game's window handles itself. A change left out of this list
/// makes Android destroy the activity and start another, mid-game — and
/// winit does not hear of the first one's end, so the game would hang.
const HANDLED: &str = "locale|layoutDirection|touchscreen|colorMode|fontWeightAdjustment\
                       |mcc|mnc|orientation|screenSize|smallestScreenSize|screenLayout|keyboard\
                       |keyboardHidden|navigation|uiMode|density|fontScale";

impl App<'_> {
    /// The manifest's text.
    ///
    /// The activity is the system's own `NativeActivity`, so the APK holds
    /// no code but the library; `extractNativeLibs` off has Android map
    /// that from the APK, where `zipalign` put it on a page.
    pub fn xml(&self) -> String {
        let icon = if self.icon {
            format!("\n        android:icon=\"{ICON}\"")
        } else {
            String::new()
        };
        let orientation = match self.orientation {
            Orientation::Landscape => "sensorLandscape",
            Orientation::Portrait => "sensorPortrait",
            Orientation::Any => "fullUser",
        };
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{id}"
    android:versionCode="{version_code}"
    android:versionName="{version_name}">
    <uses-sdk android:minSdkVersion="{min_sdk}" android:targetSdkVersion="{target_sdk}" />
    <uses-permission android:name="android.permission.INTERNET" />
    <application
        android:label="{label}"{icon}
        android:appCategory="game"
        android:hasCode="false"
        android:extractNativeLibs="false"
        android:theme="@android:style/Theme.Black.NoTitleBar.Fullscreen">
        <activity
            android:name="android.app.NativeActivity"
            android:exported="true"
            android:launchMode="singleTask"
            android:screenOrientation="{orientation}"
            android:configChanges="{HANDLED}">
            <meta-data android:name="android.app.lib_name" android:value="{library}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
            id = self.id,
            version_code = self.version_code,
            version_name = text(self.version_name),
            min_sdk = self.min_sdk,
            target_sdk = self.target_sdk,
            label = text(self.label),
            library = self.library,
        )
    }
}

/// `value` as an attribute's text: escaped for Android, to which `@` and
/// `?` start a reference and quotes and backslashes are syntax, and then
/// for XML.
fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for (index, c) in value.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\&quot;"),
            '@' | '?' if index == 0 => {
                out.push('\\');
                out.push(c);
            }
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: App = App {
        id: "dev.fanalor.sky",
        label: "Sky & <Rift>",
        orientation: Orientation::Landscape,
        version_name: "1.2.3",
        version_code: 1_002_003,
        icon: false,
        min_sdk: 28,
        target_sdk: 35,
        library: "sky",
    };

    #[test]
    fn the_manifest_starts_the_library_in_a_native_activity() {
        let xml = APP.xml();
        for part in [
            r#"package="dev.fanalor.sky""#,
            r#"android:versionCode="1002003""#,
            r#"android:versionName="1.2.3""#,
            r#"android:minSdkVersion="28" android:targetSdkVersion="35""#,
            r#"android:name="android.permission.INTERNET""#,
            r#"android:label="Sky &amp; &lt;Rift&gt;""#,
            r#"android:hasCode="false""#,
            r#"android:name="android.app.NativeActivity""#,
            r#"android:name="android.app.lib_name" android:value="sky""#,
            r#"android:screenOrientation="sensorLandscape""#,
            r#"|screenLayout|keyboard|keyboardHidden|"#,
            r#"android:exported="true""#,
        ] {
            assert!(xml.contains(part), "{part} in\n{xml}");
        }
        assert!(!xml.contains("android:icon"));
    }

    #[test]
    fn an_icon_and_an_orientation_are_written() {
        let app = App {
            icon: true,
            orientation: Orientation::Portrait,
            ..APP
        };
        assert!(app.xml().contains(r#"android:icon="@mipmap/icon""#));
        assert!(app.xml().contains(r#""sensorPortrait""#));
    }

    #[test]
    fn a_name_is_never_read_as_syntax() {
        assert_eq!(text(r#"Rock 'n' "Roll""#), r"Rock \'n\' \&quot;Roll\&quot;");
        assert_eq!(text("@home?"), r"\@home?");
        assert_eq!(text("a\\n\nb"), "a\\\\n b");
    }
}
