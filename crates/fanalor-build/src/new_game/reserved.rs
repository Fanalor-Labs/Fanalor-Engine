//! The names a game's type cannot take: those the template's code spells
//! beside it.
//!
//! The game's type is declared at its crate's root (`pub struct
//! {{type}};`) and imported into `src/start.rs`, so it shares a namespace
//! with what those files import (`Vec2`, `World`), declare (`Player`) and
//! take from the prelude (`Default`, `Some`): a game called `world` would
//! be a `World` beside `fanalor_ecs::World`, and not compile (E0255).
//! Read from the template's text, not listed by hand, so a name the
//! template starts using is refused the day it does.

use std::collections::BTreeSet;

/// The capitalised names the code of `files` spells in its own scope, in
/// every file that holds the game's type (`{{type}}`): not in a comment or
/// a string, and not after a path's `::` but in a `use` — `Vec3::ZERO`
/// brings no `ZERO` into scope. And `Self`, which no type can be called.
pub(super) fn reserved<'a>(files: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    let mut names = BTreeSet::from(["Self"]);
    for text in files.filter(|text| text.contains("{{type}}")) {
        names.extend(scoped_names(text));
    }
    names
}

/// What a file's code spells in scope, as [`reserved`] counts it.
fn scoped_names(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut in_use = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                // A comment, to the end of its line.
                i = text[i..].find('\n').map_or(bytes.len(), |end| i + end);
            }
            b'"' => {
                // A string, to its closing quote; `\"` does not close it.
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            b'\'' => {
                // A character, `'"'` or `'\''` among them; a lifetime is only
                // its quote.
                i += match (bytes.get(i + 1), bytes.get(i + 2)) {
                    (Some(b'\\'), _) => text
                        .get(i + 3..)
                        .and_then(|rest| rest.find('\''))
                        .map_or(bytes.len(), |end| end + 4),
                    (Some(_), Some(b'\'')) => 3,
                    _ => 1,
                };
            }
            b';' => {
                in_use = false;
                i += 1;
            }
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let name = &text[start..i];
                let after_path = text[..start].ends_with("::");
                if name == "use" {
                    in_use = true;
                } else if name.starts_with(|c: char| c.is_ascii_uppercase())
                    && (in_use || !after_path)
                {
                    names.push(name);
                }
            }
            byte if byte.is_ascii_digit() => {
                // A number, suffix and all: `1.0f32` names nothing.
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    names.into_iter()
}
