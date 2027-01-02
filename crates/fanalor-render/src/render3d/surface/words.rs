//! A WGSL source cut into its tokens, comments and blank space left out:
//! enough to find what a material declares or reads without parsing it.

/// The tokens of `source`, in order: each word — a run of letters, digits
/// and `_`, WGSL's XID identifiers but for a combining mark inside one,
/// which would cut it short — and each other character that is not blank,
/// alone. The comments are skipped as naga's lexer skips them (`//` to the
/// line's end, `/* */` nested). Cheap enough for the editor's draft, which
/// composes every frame.
pub(super) fn tokens(source: &str) -> impl Iterator<Item = &str> {
    let mut rest = source;
    std::iter::from_fn(move || {
        while let Some(c) = rest.chars().next() {
            if let Some(comment) = rest.strip_prefix("//") {
                rest = comment.find(is_line_end).map_or("", |end| &comment[end..]);
            } else if let Some(comment) = rest.strip_prefix("/*") {
                rest = block_comment_end(comment);
            } else if is_blank(c) {
                rest = &rest[c.len_utf8()..];
            } else {
                let end = if is_word(c) {
                    rest.find(|c: char| !is_word(c)).unwrap_or(rest.len())
                } else {
                    c.len_utf8()
                };
                let (token, after) = rest.split_at(end);
                rest = after;
                return Some(token);
            }
        }
        None
    })
}

/// What follows the block comment whose `/*` came just before `rest`:
/// nested comments counted, the first character after the opening never
/// closing it (naga's lexer: `/*/` is still open); `""` when unterminated.
fn block_comment_end(rest: &str) -> &str {
    let mut chars = rest.chars();
    let mut depth = 1u32;
    let mut previous = chars.next();
    while let Some(c) = chars.next() {
        match (previous, c) {
            (Some('*'), '/') => {
                previous = None;
                depth -= 1;
                if depth == 0 {
                    return chars.as_str();
                }
            }
            (Some('/'), '*') => {
                previous = None;
                depth += 1;
            }
            _ => previous = Some(c),
        }
    }
    ""
}

/// Where a `//` comment ends: naga's `is_comment_end`.
fn is_line_end(c: char) -> bool {
    matches!(
        c,
        '\u{000a}'..='\u{000d}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

/// WGSL's blank space (Unicode `Pattern_White_Space`): naga's
/// `is_blankspace`.
fn is_blank(c: char) -> bool {
    matches!(
        c,
        '\u{0020}' | '\u{0009}'
            ..='\u{000d}' | '\u{0085}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

/// A character of a word: an identifier's, a keyword's or a number's.
fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_cut_into_words_and_signs_without_its_comments() {
        let found: Vec<&str> =
            tokens("fn a_1(in: X) // time\n/* frame /* x */ */{in.time}").collect();
        assert_eq!(
            found,
            ["fn", "a_1", "(", "in", ":", "X", ")", "{", "in", ".", "time", "}"]
        );
        assert_eq!(tokens("/* unterminated").count(), 0);
    }
}
