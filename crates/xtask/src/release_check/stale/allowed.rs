//! The byte ranges of a page the stale scan leaves alone: the rules'
//! passages (a `<style>` block, a card listing past releases) and
//! mentions (a library's version).

use std::ops::Range;

use super::super::rules::{around_version, Allowed};
use super::super::version::token_at;

/// Every range of `text` one of `allowed` covers. Mentions whose text is
/// malformed cover nothing; the rules are checked when they are read.
pub fn ranges(text: &str, allowed: &[&Allowed]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for place in allowed {
        match place {
            Allowed::Passage { from, to, .. } if !from.is_empty() => {
                let mut at = 0;
                while let Some(start) = text[at..].find(from.as_str()).map(|i| at + i) {
                    let inside = start + from.len();
                    let end = match text[inside..].find(to.as_str()) {
                        Some(i) if !to.is_empty() => inside + i + to.len(),
                        _ => text.len(),
                    };
                    found.push(start..end);
                    at = end.max(inside);
                }
            }
            Allowed::Passage { .. } => {}
            Allowed::Mention { text: mention, .. } => {
                let Ok((before, after)) = around_version("allowed mention", mention) else {
                    continue;
                };
                let mut at = 0;
                while let Some(start) = text[at..].find(before).map(|i| at + i + before.len()) {
                    if let Some(token) = token_at(&text[start..]) {
                        if text[start + token.len()..].starts_with(after) {
                            found.push(start..start + token.len());
                        }
                    }
                    at = start;
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(from: &str, to: &str) -> Allowed {
        Allowed::Passage {
            files: vec![],
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn a_passage_runs_across_lines_to_its_end_and_a_mention_is_its_token() {
        let text = "a <style>\nx: 0.05;\n</style> b <p style=\"w: 0.5em\"> symphonia 0.6.";
        let style = passage("<style", "</style>");
        let attribute = passage(" style=\"", "\"");
        let mention = Allowed::Mention {
            files: vec![],
            text: "symphonia {version}".into(),
        };
        let found = ranges(text, &[&style, &attribute, &mention]);
        let covered: Vec<&str> = found.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(
            covered,
            ["<style>\nx: 0.05;\n</style>", " style=\"w: 0.5em\"", "0.6"]
        );
    }

    #[test]
    fn an_unclosed_passage_runs_to_the_end() {
        let text = "<style> 0.5";
        let found = ranges(text, &[&passage("<style", "</style>")]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0], 0..text.len());
    }
}
