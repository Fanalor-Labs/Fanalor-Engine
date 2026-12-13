//! A Rust file read line by line as the rules see it: its code with the
//! comments taken out and the inside of every string and character literal
//! blanked, so `".unwrap()"` in a message or `println!` in a doc comment is
//! not code; and which lines carry a comment, and of which kind.

/// One line of a Rust file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// The line as written.
    pub text: String,
    /// The line's code: comments removed, a literal's contents replaced by
    /// spaces (its quotes kept).
    pub code: String,
    /// It holds a `//` or `/* */` comment that is not a doc comment.
    pub comment: bool,
    /// It holds a doc comment: `///`, `//!`, `/** */` or `/*! */`.
    pub doc: bool,
    /// It starts inside a string literal opened on an earlier line: text
    /// the program holds, so it counts as code though `code` is blank.
    pub literal: bool,
}

/// Where the lexer is when a line ends: comments and strings run on.
#[derive(Clone, Copy)]
enum State {
    Code,
    /// Inside a block comment, nested `depth` deep.
    Block {
        depth: u32,
        doc: bool,
    },
    /// Inside `"…"`.
    Str,
    /// Inside `r#"…"#`, closed by `"` and that many `#`.
    Raw {
        hashes: usize,
    },
}

/// `text`'s lines, as the rules read them.
pub fn lines(text: &str) -> Vec<Line> {
    let mut state = State::Code;
    text.lines()
        .map(|line| {
            let chars: Vec<char> = line.chars().collect();
            let literal = matches!(state, State::Str | State::Raw { .. });
            let (mut read, next) = lex(&chars, state);
            read.literal = literal;
            state = next;
            read.text = line.to_owned();
            read
        })
        .collect()
}

fn lex(chars: &[char], mut state: State) -> (Line, State) {
    let mut line = Line::default();
    let at = |i: usize| chars.get(i).copied();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match state {
            State::Block { depth, doc } => {
                mark(&mut line, doc);
                if c == '*' && at(i + 1) == Some('/') {
                    state = if depth == 1 {
                        State::Code
                    } else {
                        State::Block {
                            depth: depth - 1,
                            doc,
                        }
                    };
                    i += 2;
                } else if c == '/' && at(i + 1) == Some('*') {
                    state = State::Block {
                        depth: depth + 1,
                        doc,
                    };
                    i += 2;
                } else {
                    i += 1;
                }
            }
            State::Str => {
                if c == '\\' {
                    line.code.push_str("  ");
                    i += 2;
                } else if c == '"' {
                    line.code.push('"');
                    state = State::Code;
                    i += 1;
                } else {
                    line.code.push(' ');
                    i += 1;
                }
            }
            State::Raw { hashes } => {
                if c == '"' && (1..=hashes).all(|k| at(i + k) == Some('#')) {
                    line.code.push('"');
                    state = State::Code;
                    i += 1 + hashes;
                } else {
                    line.code.push(' ');
                    i += 1;
                }
            }
            State::Code => {
                if c == '/' && at(i + 1) == Some('/') {
                    // `///` and `//!` are doc comments; `////` is not.
                    let doc = (at(i + 2) == Some('/') && at(i + 3) != Some('/'))
                        || at(i + 2) == Some('!');
                    mark(&mut line, doc);
                    break;
                }
                if c == '/' && at(i + 1) == Some('*') {
                    let doc = (at(i + 2) == Some('*') && !matches!(at(i + 3), Some('*' | '/')))
                        || at(i + 2) == Some('!');
                    mark(&mut line, doc);
                    state = State::Block { depth: 1, doc };
                    i += 2;
                    continue;
                }
                if c == '"' {
                    line.code.push('"');
                    state = State::Str;
                    i += 1;
                    continue;
                }
                if let Some(hashes) = raw_string(chars, i) {
                    line.code.push('"');
                    state = State::Raw { hashes };
                    i += 2 + hashes;
                    continue;
                }
                if c == '\'' {
                    if let Some(end) = char_literal(chars, i) {
                        line.code.push_str("' '");
                        i = end + 1;
                        continue;
                    }
                }
                line.code.push(c);
                i += 1;
            }
        }
    }
    (line, state)
}

fn mark(line: &mut Line, doc: bool) {
    if doc {
        line.doc = true;
    } else {
        line.comment = true;
    }
}

/// The number of `#` when `chars[i]` starts a raw string's `r#…"` (or the
/// `r` of `br"` and `cr"`), not an identifier ending in `r`.
fn raw_string(chars: &[char], i: usize) -> Option<usize> {
    if chars[i] != 'r' {
        return None;
    }
    let before = i.checked_sub(1).map(|j| chars[j]);
    let starts = match before {
        None => true,
        Some('b' | 'c') => i < 2 || !is_ident(chars[i - 2]),
        Some(c) => !is_ident(c),
    };
    if !starts {
        return None;
    }
    let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
    (chars.get(i + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// Where a character literal starting at `chars[i]` (a `'`) ends — its
/// closing `'` — or `None` for a lifetime or a label.
fn char_literal(chars: &[char], i: usize) -> Option<usize> {
    match chars.get(i + 1)? {
        '\\' => (i + 3..chars.len()).find(|&j| chars[j] == '\''),
        '\'' => None,
        _ => (chars.get(i + 2) == Some(&'\'')).then_some(i + 2),
    }
}

/// Whether `c` can be part of an identifier.
pub fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `code` holds `word` as a whole token: no identifier character
/// right before or after it.
pub fn has_word(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> Vec<String> {
        lines(text).into_iter().map(|line| line.code).collect()
    }

    #[test]
    fn comments_are_taken_out_and_kinds_told_apart() {
        let read = lines("a(); // why\n/// doc\n//! crate\n//// rule\nb(); /* x */ c();\n");
        assert_eq!(read[0].code, "a(); ");
        assert!(read[0].comment && !read[0].doc);
        assert!(read[1].doc && !read[1].comment);
        assert!(read[2].doc);
        assert!(read[3].comment && !read[3].doc);
        assert_eq!(read[4].code, "b();  c();");
        assert!(read[4].comment);
    }

    #[test]
    fn a_block_comment_runs_over_lines_and_nests() {
        let read = lines("/* a\n/* b */ x.unwrap()\n*/ y();\n/** doc */\n");
        assert_eq!(read[1].code, "");
        assert!(read[1].comment);
        assert_eq!(read[2].code, " y();");
        assert!(read[3].doc);
    }

    #[test]
    fn literals_are_blanked_but_lifetimes_are_code() {
        assert_eq!(code(r#"f(".unwrap()");"#), [r#"f("         ");"#]);
        assert_eq!(
            code(r#"f("a\"b", 'c', '\'', '\n');"#),
            [r#"f("    ", ' ', ' ', ' ');"#]
        );
        assert_eq!(code("fn f<'a>(x: &'a str) {}"), ["fn f<'a>(x: &'a str) {}"]);
        assert_eq!(
            code(r###"f(r#"a "quoted" b"#, br"x");"###),
            [r#"f("            ", b" ");"#]
        );
        assert_eq!(
            code(r###"f(cr"a.unwrap()", cr#"b"#, c"c");"###),
            [r#"f(c"          ", c" ", c" ");"#]
        );
        assert_eq!(
            code("let bar = 1; let cr = 2;"),
            ["let bar = 1; let cr = 2;"],
            "an identifier ending in r"
        );
        assert_eq!(
            code("f(\"line one\nline // two\").g();"),
            ["f(\"        ", "           \").g();"]
        );
    }

    #[test]
    fn a_line_inside_a_multi_line_string_is_marked() {
        let read = lines("const S: &str = \"one\n\ntwo\";\nconst R: &str = r#\"\nx\n\"#;\n");
        let literal: Vec<bool> = read.iter().map(|line| line.literal).collect();
        assert_eq!(literal, [false, true, true, false, true, true]);
    }

    #[test]
    fn a_word_is_a_whole_token() {
        assert!(has_word("x.print!()", "print!"));
        assert!(!has_word("eprint!()", "print!"));
        assert!(has_word("fn main", "fn"));
        assert!(!has_word("fnord", "fn"));
    }
}
