//! The lines `cargo build --message-format json` writes on stdout, read as
//! far as the Hub needs them.

use std::path::PathBuf;

use serde_json::Value;

/// A unit cargo finished: compiled now, or found fresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// The package it belongs to, cargo's package id.
    pub package_id: String,
    /// The target's name: the crate, or the binary.
    pub target: String,
    /// The executable it made, for a binary.
    pub executable: Option<PathBuf>,
    /// Whether it was already built.
    pub fresh: bool,
}

/// One line of cargo's JSON stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargoMessage {
    /// A unit is done (`compiler-artifact`).
    Artifact(Artifact),
    /// The compiler said something (`compiler-message`): its level
    /// (`error`, `warning`, …) and the message as a terminal shows it.
    Diagnostic {
        /// `error`, `warning`, `note`, …
        level: String,
        /// The whole message, source lines and all.
        rendered: String,
    },
    /// The build ended (`build-finished`).
    Finished {
        /// Whether it built.
        success: bool,
    },
    /// Anything else: a build script's output, a timing.
    Other,
}

/// `line` read; `None` when it is not JSON (a line a build script printed
/// straight to stdout, which cargo passes through).
pub fn parse_line(line: &str) -> Option<CargoMessage> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let text = |value: &Value| value.as_str().map(str::to_owned);
    Some(match value["reason"].as_str()? {
        "compiler-artifact" => CargoMessage::Artifact(Artifact {
            package_id: text(&value["package_id"])?,
            target: text(&value["target"]["name"]).unwrap_or_default(),
            executable: text(&value["executable"]).map(PathBuf::from),
            fresh: value["fresh"].as_bool().unwrap_or(false),
        }),
        "compiler-message" => {
            let message = &value["message"];
            CargoMessage::Diagnostic {
                level: text(&message["level"]).unwrap_or_default(),
                rendered: text(&message["rendered"])
                    .or_else(|| text(&message["message"]))
                    .unwrap_or_default(),
            }
        }
        "build-finished" => CargoMessage::Finished {
            success: value["success"].as_bool().unwrap_or(false),
        },
        _ => CargoMessage::Other,
    })
}
