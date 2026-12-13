//! Which lines of a file only a test build compiles: each item under a
//! `#[cfg(test)]` (or `#[cfg(all(test, …))]`) attribute, from the attribute
//! to the item's closing brace or semicolon, and the whole file under a
//! `#![cfg(test)]`.

use super::source::Line;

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
    let mut i = 0;
    while i < chars.len() {
        if chars[i].1 != '#' {
            i += 1;
            continue;
        }
        let inner = chars.get(i + 1).is_some_and(|&(_, c)| c == '!');
        let open = if inner { i + 2 } else { i + 1 };
        if chars.get(open).map(|&(_, c)| c) != Some('[') {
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
        if !is_test_cfg(&attribute) {
            i = close + 1;
            continue;
        }
        if inner {
            // `#![cfg(test)]` covers whatever holds it: at a file's top, the
            // file.
            test.iter_mut().for_each(|line| *line = true);
            return test;
        }
        let end = item_end(&chars, close + 1).unwrap_or(chars.len() - 1);
        for flag in &mut test[chars[i].0..=chars[end].0] {
            *flag = true;
        }
        i = end + 1;
    }
    test
}

/// Whether an attribute's text, whitespace taken out, compiles its item in
/// test builds only.
fn is_test_cfg(attribute: &str) -> bool {
    attribute == "cfg(test)" || attribute.starts_with("cfg(all(test,")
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

/// Where the item that starts at `from` ends: its `;` outside any bracket,
/// or the brace that closes its first `{`.
fn item_end(chars: &[(usize, char)], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &(_, c)) in chars.iter().enumerate().skip(from) {
        match c {
            '{' if depth == 0 => return matching(chars, i),
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = depth.checked_sub(1)?,
            ';' if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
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
            flags("//! A helper.\n#![cfg(test)]\nfn a() {}\n"),
            [true; 3]
        );
    }
}
