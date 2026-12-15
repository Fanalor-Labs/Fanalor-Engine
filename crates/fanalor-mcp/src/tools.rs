//! What each tool does, apart from the protocol: plain functions over a
//! [`Project`](crate::Project), answering JSON or an error a client can
//! read and act on.

pub mod assets;
pub mod discovery;
pub mod editor;
pub mod photometric;
pub mod prefab;
pub mod project;
pub mod run;
pub mod scene_edit;
pub mod scene_read;

use std::fmt;

/// A tool that could not do what it was asked, in words for the client.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so a struct literal outside
/// this crate does not compile (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_mcp::tools::ToolError as S;
///
/// fn rebuilt(s: S) -> S {
///     S(s.0)
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolError(pub String);

impl ToolError {
    /// The error any engine or IO failure `cause` names, as the client
    /// reads it.
    pub fn from_cause(cause: impl fmt::Display) -> Self {
        Self(cause.to_string())
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ToolError {}

/// What a tool answers.
pub type ToolResult = Result<serde_json::Value, ToolError>;
