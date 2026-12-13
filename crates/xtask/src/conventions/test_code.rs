//! Which lines of a file only a test build compiles: each item under a
//! `#[cfg(test)]` (or `#[cfg(all(test, …))]`) attribute, from the attribute
//! to the end of the item (its closing brace or semicolon, or the comma
//! after a field, variant or match arm); a block under an inner
//! `#![cfg(test)]`, the whole file when it heads the file.

use super::source::{is_ident, Line};

/// One flag per line of `lines`: whether it is test code.
pub fn test_lines(lines: &[Line]) -> Vec<bool> {
    let chars: Vec<(usize, char)> = lines
        .iter()
        .enumerate()
        .flat_map(|(index, line)| {
            line.code
                .chars()
                .chain(std::iter::once('\n'))
                .map(move |c| (index, c))
        })
        .collect();
    let mut test = vec![false; lines.len()];
    // Whether an item has begun: an inner attribute after one belongs to
    // the block that holds it, not to the file.
    let mut in_items = false;
    let mut i = 0;
    while i < chars.len() {
        if chars[i].1 != '#' {
            in_items |= !chars[i].1.is_whitespace();
            i += 1;
            continue;
        }
        let inner = chars.get(i + 1).is_some_and(|&(_, c)| c == '!');
        let open = if inner { i + 2 } else { i + 1 };
        if chars.get(open).map(|&(_, c)| c) != Some('[') {
            in_items = true;
            i += 1;
            continue;
        }
        let Some(close) = matching(&chars, open) else {
            break;
        };
        let attribute: String = chars[open + 1..close]
            .iter()
            .map(|&(_, c)| c)
            .filter(|c| !c.is_whitespace())
            .collect();
        let at_top = inner && !in_items;
        in_items |= !inner;
        if !is_test_cfg(&attribute) {
            i = close + 1;
            continue;
        }
        // The span the attribute covers: the file, the block holding an
        // inner one, or the item after an outer one. When that end cannot
        // be found, only the attribute itself.
        let (first, last) = if at_top {
            (0, chars.len() - 1)
        } else if inner {
            enclosing_block(&chars, i).unwrap_or((i, close))
        } else {
            (i, item_end(&chars, close + 1).unwrap_or(close))
        };
        for flag in &mut test[chars[first].0..=chars[last].0] {
            *flag = true;
        }
        i = last.max(close) + 1;
    }
    test
}

/// Whether an attribute's text, whitespace taken out, compiles what it
/// marks in test builds only: `cfg(test)`, or a `cfg(all(…))` that has
/// `test` among its conditions (not under a `not` or an `any`).
fn is_test_cfg(attribute: &str) -> bool {
    attribute
        .strip_prefix("cfg(")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(requires_test)
}

/// Whether the cfg predicate `predicate` holds only when `test` does.
fn requires_test(predicate: &str) -> bool {
    match predicate
        .strip_prefix("all(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(conditions) => split_top(conditions).any(requires_test),
        None => predicate == "test",
    }
}

/// The comma-separated parts of `list`, splitting only outside brackets.
fn split_top(list: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in list.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&list[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&list[start..]);
    parts.into_iter()
}

/// The index of the bracket that closes the one at `open`.
fn matching(chars: &[(usize, char)], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &(_, c)) in chars.iter().enumerate().skip(open) {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The `{` and `}` of the innermost block around `at`.
fn enclosing_block(chars: &[(usize, char)], at: usize) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    for i in (0..at).rev() {
        match chars[i].1 {
            '}' | ')' | ']' => depth += 1,
            '{' if depth == 0 => return Some((i, matching(chars, i)?)),
            '(' | '[' | '{' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

/// Where the item that starts at `from` ends: its `;`; the brace that
/// closes its first `{`; or, for a field, a variant, an argument or a match
/// arm, the `,` after it or the line before the bracket that closes the
/// list it is in. Commas inside generics and a `where` clause do not end
/// an item.
fn item_end(chars: &[(usize, char)], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut angles = 0usize;
    let mut in_where = false;
    for (i, &(_, c)) in chars.iter().enumerate().skip(from) {
        let before = i.checked_sub(1).filter(|&b| b >= from).map(|b| chars[b].1);
        match c {
            '{' if depth == 0 => return matching(chars, i),
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' if depth == 0 => return Some(i.checked_sub(1)?.max(from)),
            ']' | ')' | '}' => depth -= 1,
            ';' if depth == 0 => return Some(i),
            ',' if depth == 0 && angles == 0 && !in_where => return Some(i),
            '<' if depth == 0 && before.is_some_and(|b| is_ident(b) || b == ':') => angles += 1,
            '>' if depth == 0 && angles > 0 && before.is_some_and(|b| b != '-' && b != '=') => {
                angles -= 1;
            }
            'w' if depth == 0 && keyword_at(chars, i, "where") => in_where = true,
            _ => {}
        }
    }
    None
}

/// Whether the word `word` starts at `at`, not as part of a longer name.
fn keyword_at(chars: &[(usize, char)], at: usize, word: &str) -> bool {
    let after = at + word.chars().count();
    let starts = at == 0 || !is_ident(chars[at - 1].1);
    let ends = chars.get(after).is_none_or(|&(_, c)| !is_ident(c));
    starts
        && ends
        && chars
            .get(at..after)
            .is_some_and(|span| span.iter().map(|&(_, c)| c).eq(word.chars()))
}

#[cfg(test)]
mod tests {
    use super::super::source::lines;
    use super::*;

    fn flags(text: &str) -> Vec<bool> {
        test_lines(&lines(text))
    }

    #[test]
    fn a_test_module_is_test_code_to_its_closing_brace() {
        let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() { c(); }\n}\nfn d() {}\n";
        assert_eq!(flags(text), [false, true, true, true, true, false]);
    }

    #[test]
    fn a_declaration_ends_at_its_semicolon() {
        let text = "#[cfg(test)]\nmod fixture;\nconst X: [u8; 2] = [0; 2];\n\
                    #[cfg(all(test, debug_assertions))] const Y: [u8; 1] = [0; 1];\nfn z() {}\n";
        assert_eq!(flags(text), [true, true, false, true, false]);
    }

    #[test]
    fn other_attributes_and_strings_do_not_count() {
        let text = "#[cfg(not(test))]\nfn a() {}\n#[cfg(test)]\n#[derive(Debug)]\n\
                    struct S {\n    a: &'static str,\n}\nfn b() { \"}\" ; }\n";
        assert_eq!(
            flags(text),
            [false, false, true, true, true, true, true, false]
        );
    }

    #[test]
    fn an_inner_cfg_test_makes_the_whole_file_test_code() {
        assert_eq!(
            flags("//! A helper.\n#![allow(dead_code)]\n#![cfg(test)]\nfn a() {}\n"),
            [true; 4]
        );
    }

    #[test]
    fn an_inner_cfg_test_inside_a_module_covers_that_module() {
        let text = "fn a() {}\nmod b {\n    #![cfg(test)]\n    fn c() {}\n}\nfn d() {}\n";
        assert_eq!(flags(text), [false, true, true, true, true, false]);
    }

    #[test]
    fn a_field_a_variant_and_an_arm_end_at_their_comma() {
        let text = "struct S {\n    #[cfg(test)]\n    a: HashMap<u8, u8>,\n    b: u8,\n}\n\
                    enum E {\n    #[cfg(test)]\n    T(u8, u8),\n    U,\n}\n\
                    fn f(e: E) {\n    match e {\n        #[cfg(test)]\n        E::T(..) => {}\n        E::U => g(),\n    }\n}\n\
                    struct L {\n    #[cfg(test)]\n    last: u8\n}\nfn h() {}\n";
        let expected = [
            false, true, true, false, false, // S
            false, true, true, false, false, // E
            false, false, true, true, false, false, false, // f
            false, true, true, false, false, // L, h
        ];
        assert_eq!(flags(text), expected);
    }

    #[test]
    fn generics_and_where_clauses_do_not_end_an_item() {
        let text = "#[cfg(test)]\nfn a<A, B>(x: A) -> Result<A, B>\nwhere\n    A: Copy,\n    B: Copy,\n{\n    x\n}\nfn z() {}\n";
        assert_eq!(
            flags(text),
            [true, true, true, true, true, true, true, true, false]
        );
    }

    #[test]
    fn an_unended_item_marks_only_its_attribute() {
        assert_eq!(
            flags("fn a() {}\n#[cfg(test)]\nfn b() {\n"),
            [false, true, false]
        );
    }

    #[test]
    fn test_among_the_conditions_of_all_counts_and_under_not_or_any_does_not() {
        assert!(is_test_cfg("cfg(all(not(target_arch=\"wasm32\"),test))"));
        assert!(is_test_cfg("cfg(all(unix,all(test,debug_assertions)))"));
        assert!(!is_test_cfg("cfg(all(unix,not(test)))"));
        assert!(!is_test_cfg("cfg(any(test,feature=\"x\"))"));
        assert!(!is_test_cfg("cfg(not(test))"));
    }
}
