//! Which processor a build is for, and what each tool calls it.

/// What the APK is opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// 64-bit ARM, which every phone Google Play still serves new games to
    /// has.
    Phone,
    /// The emulator on a PC, an x86-64 Android. Some of its images open a
    /// phone's APK by translating it, and there an optimised one was seen
    /// to die as it opens (issue #291); one of the emulator's own
    /// processor runs with no translation, and faster.
    Emulator,
}

impl Machine {
    /// The Rust target, and the NDK's name for it.
    pub fn target(self) -> &'static str {
        match self {
            Self::Phone => "aarch64-linux-android",
            Self::Emulator => "x86_64-linux-android",
        }
    }

    /// Android's name for it: the library's folder in an APK.
    pub fn abi(self) -> &'static str {
        match self {
            Self::Phone => "arm64-v8a",
            Self::Emulator => "x86_64",
        }
    }

    /// The file name of the APK of the game `name`: two, so that the one
    /// for the emulator is not handed to a phone, which refuses it.
    pub fn apk(self, name: &str) -> String {
        match self {
            Self::Phone => format!("{name}.apk"),
            Self::Emulator => format!("{name}-emulator.apk"),
        }
    }

    /// What it is, for who reads the build's output.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Phone => "Android",
            Self::Emulator => "the Android emulator (x86-64)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_the_folder_android_looks_in_for_its_target() {
        let names = |machine: Machine| (machine.target(), machine.abi());
        assert_eq!(
            names(Machine::Phone),
            ("aarch64-linux-android", "arm64-v8a")
        );
        assert_eq!(names(Machine::Emulator), ("x86_64-linux-android", "x86_64"));
    }
}
