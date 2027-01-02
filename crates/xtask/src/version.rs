//! A release's version as the repository writes it — `0.5.1`, or `0.5` for
//! a minor line — and finding one in a line of text.

use std::cmp::Ordering;
use std::fmt;

/// Numbers between dots: `0.5.1`, `0.5`. Compared with trailing zeros past
/// the minor dropped, so `0.5` and `0.5.0` are one version: a page that said
/// "0.5" named 0.5.0 while it was current, and names no release after it.
#[derive(Clone, Debug)]
pub struct Version {
    parts: Vec<u32>,
}

impl Version {
    /// Parses `text` whole: one or more numbers joined by single dots, none
    /// with a leading zero (semver's rule), so CSS's `0.05` is no `0.5`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let parts = text
            .split('.')
            .map(|part| {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(format!("`{text}` is not a version (numbers between dots)"));
                }
                if part.len() > 1 && part.starts_with('0') {
                    return Err(format!("`{text}` has a number with a leading zero"));
                }
                part.parse::<u32>()
                    .map_err(|_| format!("`{text}` has a number too large for a version"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { parts })
    }

    /// Parses a release's version: exactly `X.Y.Z`, as `--version` and the
    /// workspace's manifest must give it.
    pub fn release(text: &str) -> Result<Self, String> {
        let version = Self::parse(text).map_err(|error| format!("{error}; a release is X.Y.Z"))?;
        if version.parts.len() != 3 {
            return Err(format!(
                "`{text}` is not a release's version: X.Y.Z, three numbers"
            ));
        }
        Ok(version)
    }

    /// The major version: `0` for `0.5.1`.
    pub fn major(&self) -> u32 {
        self.number(0)
    }

    /// The minor line this version belongs to: `0.5` for `0.5.1`.
    pub fn series(&self) -> Self {
        Self {
            parts: self.parts.iter().copied().take(2).collect(),
        }
    }

    /// The next patch of its line: `0.5.2` after `0.5.1`.
    pub fn next_patch(&self) -> Self {
        Self {
            parts: vec![self.number(0), self.number(1), self.number(2) + 1],
        }
    }

    /// The next minor line's first release: `0.6.0` after `0.5.1`.
    pub fn next_minor(&self) -> Self {
        Self {
            parts: vec![self.number(0), self.number(1) + 1, 0],
        }
    }

    /// The next major's first release: `1.0.0` after `0.5.1`.
    pub fn next_major(&self) -> Self {
        Self {
            parts: vec![self.number(0) + 1, 0, 0],
        }
    }

    /// Whether it is written as a minor line, two numbers: `0.5`.
    pub fn is_line(&self) -> bool {
        self.parts.len() <= 2
    }

    /// Whether semver lets this release break an API: a new major
    /// (`1.0.0`, `2.0.0`), or before 1.0 a new minor (`0.6.0`). A patch,
    /// or a minor past 1.0 (`1.1.0`), may not.
    pub fn may_break(&self) -> bool {
        self.number(2) == 0 && (self.number(0) == 0 || self.number(1) == 0)
    }

    /// The number at `at`, 0 when it is not written.
    fn number(&self, at: usize) -> u32 {
        self.parts.get(at).copied().unwrap_or(0)
    }

    /// The parts with trailing zeros past the minor dropped.
    fn normal(&self) -> &[u32] {
        let mut end = self.parts.len();
        while end > 2 && self.parts[end - 1] == 0 {
            end -= 1;
        }
        &self.parts[..end]
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.normal() == other.normal()
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.normal().cmp(other.normal())
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text: Vec<String> = self.parts.iter().map(u32::to_string).collect();
        f.write_str(&text.join("."))
    }
}

/// The version-shaped token starting at `text`'s first byte, if one does:
/// digits, then any `.digits`. A dot not followed by a digit ends it, so
/// `0.5.x` reads `0.5` and a sentence's `0.5.` reads `0.5`.
pub fn token_at(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut end = digits(0);
    if end == 0 {
        return None;
    }
    while end + 1 < bytes.len() && bytes[end] == b'.' {
        let more = digits(end + 1);
        if more == 0 {
            break;
        }
        end += 1 + more;
    }
    Some(&text[..end])
}

/// Every version-shaped token in `line` with a dot in it (`0.5`, `0.5.1`;
/// a bare `7` is a number, not a version), with its byte offset. A token
/// starts where no digit or dot comes before it, so `10.5` is one token,
/// not `0.5` inside it.
pub fn tokens(line: &str) -> Vec<(usize, &str)> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let starts = bytes[at].is_ascii_digit()
            && (at == 0 || !(bytes[at - 1].is_ascii_digit() || bytes[at - 1] == b'.'));
        if !starts {
            at += 1;
            continue;
        }
        let token = token_at(&line[at..]).unwrap_or_default();
        if token.contains('.') {
            found.push((at, token));
        }
        at += token.len().max(1);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn a_minor_names_its_zero_patch_and_no_later_one() {
        assert_eq!(v("0.5"), v("0.5.0"));
        assert_ne!(v("0.5"), v("0.5.1"));
        assert!(v("0.5.1") > v("0.5"));
        assert!(v("0.10.0") > v("0.9.3"));
        assert_eq!(v("0.5.1").series(), v("0.5"));
        assert_eq!(v("1.10.0").major(), 1);
        assert_eq!(v("0.5.1").to_string(), "0.5.1");
    }

    #[test]
    fn the_next_release_of_each_kind_starts_the_numbers_after_it_at_zero() {
        let next = v("0.9.3");
        assert_eq!(next.next_patch().to_string(), "0.9.4");
        assert_eq!(next.next_minor().to_string(), "0.10.0");
        assert_eq!(next.next_major().to_string(), "1.0.0");
        assert_eq!(v("0.5").next_patch().to_string(), "0.5.1");
    }

    #[test]
    fn semver_lets_a_new_major_break_and_before_1_0_a_new_minor() {
        for may in ["0.6.0", "1.0.0", "2.0.0", "0.5"] {
            assert!(v(may).may_break(), "{may}");
        }
        for may_not in ["0.5.1", "1.1.0", "1.0.1", "2.3.4"] {
            assert!(!v(may_not).may_break(), "{may_not}");
        }
    }

    #[test]
    fn a_version_is_numbers_between_single_dots() {
        for bad in ["", "0.", ".5", "0..5", "v0.5", "0.5-rc1", "99999999999.0"] {
            assert!(Version::parse(bad).is_err(), "{bad:?} parsed");
        }
    }

    #[test]
    fn a_leading_zero_is_no_version_so_css_is_not_a_release() {
        assert!(Version::parse("0.05").is_err());
        assert!(Version::parse("05.1").is_err());
        assert!(Version::parse("0.10").is_ok());
        // `0.06em` reads the token `0.06`, which is no version.
        assert_eq!(token_at("0.06em"), Some("0.06"));
        assert!(Version::parse("0.06").is_err());
    }

    #[test]
    fn a_release_is_exactly_three_numbers() {
        assert_eq!(Version::release("0.5.1").expect("a release"), v("0.5.1"));
        for bad in ["5", "0.5", "05.1", "0.5.1.0", "0.05.1", "release/0.5.1"] {
            assert!(Version::release(bad).is_err(), "{bad:?} is a release");
        }
    }

    #[test]
    fn tokens_stop_at_a_dot_with_no_digit_after_it() {
        assert_eq!(token_at("0.5.x)"), Some("0.5"));
        assert_eq!(token_at("0.5.1 · MIT"), Some("0.5.1"));
        assert_eq!(token_at("0.5."), Some("0.5"));
        assert_eq!(token_at("v0.5"), None);
    }

    #[test]
    fn tokens_in_a_line_skip_bare_numbers_and_start_on_a_boundary() {
        let found = tokens("Pays the debt 0.5.0 left in 7 days; v0.4 and 10.5 and 1.2.");
        let texts: Vec<&str> = found.iter().map(|(_, t)| *t).collect();
        assert_eq!(texts, ["0.5.0", "0.4", "10.5", "1.2"]);
        assert_eq!(found[0].0, "Pays the debt ".len());
    }
}
