//! The sections a fragment may hold: Keep a Changelog's, in its order.

/// One of Keep a Changelog's sections. The order of the variants is the
/// order a release's file lists them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// New features.
    Added,
    /// Changes in existing functionality; every Breaking entry is here.
    Changed,
    /// Soon-to-be removed features.
    Deprecated,
    /// Removed features.
    Removed,
    /// Bug fixes.
    Fixed,
    /// Vulnerabilities.
    Security,
}

impl Kind {
    /// Every kind, in order.
    pub const ALL: [Kind; 6] = [
        Kind::Added,
        Kind::Changed,
        Kind::Deprecated,
        Kind::Removed,
        Kind::Fixed,
        Kind::Security,
    ];

    /// Its heading's word: `Added`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Added => "Added",
            Kind::Changed => "Changed",
            Kind::Deprecated => "Deprecated",
            Kind::Removed => "Removed",
            Kind::Fixed => "Fixed",
            Kind::Security => "Security",
        }
    }

    /// The kind a `### ` heading's word names, exactly; `None` for any
    /// other word.
    pub fn parse(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Every kind's word, for a message: `Added, Changed, …`.
    pub fn listed() -> String {
        let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_parses_back_and_nothing_else_does() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.name()), Some(kind));
        }
        for other in ["added", "Breaking", "Fixes", " Added", ""] {
            assert_eq!(Kind::parse(other), None, "{other:?}");
        }
        assert!(Kind::Added < Kind::Changed && Kind::Fixed < Kind::Security);
    }
}
