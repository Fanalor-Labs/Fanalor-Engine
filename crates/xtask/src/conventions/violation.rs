//! One place the tree breaks a convention, printed `path:line: rule:
//! message` so an editor or a terminal jumps to it.

use std::fmt;

/// A convention broken at one line of one file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// The file, from the repository's root, with `/` separators.
    pub path: String,
    /// The 1-based line.
    pub line: usize,
    /// The rule's name: `unwrap`, `module-size`, ….
    pub rule: &'static str,
    /// What is wrong, and what the convention wants instead.
    pub message: String,
}

impl Violation {
    /// Rule `rule` broken at line `line` (1-based) of `path`.
    pub fn at(path: &str, line: usize, rule: &'static str, message: impl Into<String>) -> Self {
        Self {
            path: path.to_owned(),
            line,
            rule,
            message: message.into(),
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.path, self.line, self.rule, self.message
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_violation_prints_path_line_rule_message() {
        let violation = Violation::at("crates/a/src/lib.rs", 3, "unwrap", "use `?`");
        assert_eq!(
            violation.to_string(),
            "crates/a/src/lib.rs:3: unwrap: use `?`"
        );
    }
}
