//! `lib-logic`: an engine crate's `lib.rs` declares its modules, re-exports
//! its public surface and says what the crate is; the code lives in files
//! named for what they do. (A game's `lib.rs` holds its `Game` value: a
//! game is one value, and its library is where the editor finds it.)

use crate::conventions::krate::{Crate, Role};
use crate::conventions::source::is_ident;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "lib-logic";

/// Each function with a body in an engine crate's library root, test code
/// aside.
pub fn check(krate: &Crate) -> Vec<Violation> {
    if !krate.is_engine() {
        return Vec::new();
    }
    let Some(lib) = krate
        .files
        .iter()
        .find(|file| file.role == Role::Library && file.is_crate_root(krate))
    else {
        return Vec::new();
    };
    let chars: Vec<(usize, char)> = lib
        .non_test()
        .flat_map(|(index, line)| {
            line.code
                .chars()
                .chain(std::iter::once('\n'))
                .map(move |c| (index, c))
        })
        .collect();
    bodies(&chars)
        .into_iter()
        .map(|line| {
            Violation::at(
                &lib.path,
                line + 1,
                NAME,
                "a function in `lib.rs`: move it to a file named for its concept \
                 and re-export it",
            )
        })
        .collect()
}

/// The lines of each `fn` in `chars` that has a body: a `{` comes before a
/// `;` outside its parameters. `fn(` is a function pointer's type; a `fn`
/// in a `macro_rules!` body is a template, not a function of `lib.rs`.
fn bodies(chars: &[(usize, char)]) -> Vec<usize> {
    let text: String = chars.iter().map(|&(_, c)| c).collect();
    let offsets: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let in_macro = macro_bodies(&text);
    let mut found = Vec::new();
    for (i, &(line, _)) in chars.iter().enumerate() {
        if in_macro[i] {
            continue;
        }
        let rest = &text[offsets[i]..];
        let before = i.checked_sub(1).map(|j| chars[j].1);
        if !rest.starts_with("fn")
            || before.is_some_and(is_ident)
            || !rest[2..].starts_with(char::is_whitespace)
        {
            continue;
        }
        let mut depth = 0usize;
        for c in rest[2..].chars() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                '{' if depth == 0 => {
                    found.push(line);
                    break;
                }
                ';' if depth == 0 => break,
                _ => {}
            }
        }
    }
    found
}

/// One flag per character of `text`: whether it is inside the body of a
/// `macro_rules!`, from its opening bracket to the one that closes it.
fn macro_bodies(text: &str) -> Vec<bool> {
    let chars: Vec<char> = text.chars().collect();
    let mut inside = vec![false; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        let starts = chars[i..]
            .starts_with(&['m', 'a', 'c', 'r', 'o', '_', 'r', 'u', 'l', 'e', 's', '!'])
            && (i == 0 || !is_ident(chars[i - 1]));
        if !starts {
            i += 1;
            continue;
        }
        let Some(open) = (i..chars.len()).find(|&j| matches!(chars[j], '{' | '(' | '[')) else {
            break;
        };
        let mut depth = 0usize;
        let mut end = chars.len() - 1;
        for (j, &c) in chars.iter().enumerate().skip(open) {
            match c {
                '{' | '(' | '[' => depth += 1,
                '}' | ')' | ']' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = j;
                        break;
                    }
                }
                _ => {}
            }
        }
        inside[open..=end].fill(true);
        i = end + 1;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn a_function_body_in_an_engine_lib_is_caught() {
        let lib = "\
//! A.
mod x;
pub use x::Y;
pub type Callback = Box<dyn Fn(u32) -> u32>;
pub type Pointer = fn(u32) -> u32;
pub trait T {
    fn declared(&self) -> Vec<u8>;
}
pub fn helper<T: Into<u32>>(value: T) -> u32 {
    value.into()
}
macro_rules! getter {
    ($name:ident) => {
        pub fn $name() -> u32 { 0 }
    };
}
#[cfg(test)]
mod tests {
    fn t() {}
}
";
        let engine = krate("crates/a", "a", &[("src/lib.rs", lib)]);
        let found: Vec<usize> = check(&engine).into_iter().map(|v| v.line).collect();
        assert_eq!(found, [9]);
        let game = krate("games/g", "g", &[("src/lib.rs", lib)]);
        assert!(check(&game).is_empty(), "a game's lib holds its game");
    }
}
