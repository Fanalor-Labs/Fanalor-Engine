//! Which cargo target a build's game is, and its dedicated server.

/// Which cargo target is the game: `bin` or `example` of `package`, or the
/// package's own binary when both are left out.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameBinary {
    /// The cargo package holding the game.
    pub package: String,
    /// The binary target of `package`, if it is not the package's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bin: Option<String>,
    /// The example target of `package`, in place of a binary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    /// The binary target of `package` that is the game's dedicated server,
    /// if it has one: `cargo xtask dist` packages it beside the game, with
    /// the same assets — natively, and beside a web build too, as the
    /// browsers' players need a server to join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
}

impl GameBinary {
    /// The name cargo gives the built executable, without its suffix.
    pub fn target_name(&self) -> &str {
        self.example
            .as_deref()
            .or(self.bin.as_deref())
            .unwrap_or(&self.package)
    }

    /// Whether it builds under `target/<profile>/examples` rather than
    /// beside the other binaries.
    pub fn is_example(&self) -> bool {
        self.example.is_some()
    }

    /// The `cargo build` arguments that select it.
    pub fn cargo_args(&self) -> Vec<String> {
        let mut args = vec!["--package".to_owned(), self.package.clone()];
        if let Some(example) = &self.example {
            args.extend(["--example".to_owned(), example.clone()]);
        } else if let Some(bin) = &self.bin {
            args.extend(["--bin".to_owned(), bin.clone()]);
        }
        args
    }

    /// The `cargo build` arguments that select its dedicated server, if it
    /// has one.
    pub fn server_cargo_args(&self) -> Option<Vec<String>> {
        let server = self.server.as_ref()?;
        Some(vec![
            "--package".to_owned(),
            self.package.clone(),
            "--bin".to_owned(),
            server.clone(),
        ])
    }
}

/// What every name handed to cargo may hold: a typo'd shell character in a
/// manifest must not become part of a command line.
pub(super) fn is_cargo_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
