//! `print`: a library logs through `log`, so the program that links it
//! decides where its messages go and at what level. Printing is for a
//! binary's own output — its `main.rs`, `src/bin/`, and the `cli` module a
//! library shares between its binaries' mains — build scripts (cargo's
//! protocol), examples and tests (libtest captures what a test prints),
//! the test-support crate included.

use crate::conventions::krate::{Crate, Role};
use crate::conventions::source::has_word;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "print";

/// The macros that write to stdout or stderr.
const MACROS: [&str; 5] = ["println!", "print!", "eprintln!", "eprint!", "dbg!"];

/// Each printing macro in the member's library code that is not test code;
/// none in a test-support crate.
pub fn check(krate: &Crate) -> Vec<Violation> {
    if krate.is_test_support() {
        return Vec::new();
    }
    krate
        .files
        .iter()
        .filter(|file| file.role == Role::Library)
        .flat_map(|file| {
            file.non_test().filter_map(|(index, line)| {
                let found = MACROS.iter().find(|name| has_word(&line.code, name))?;
                Some(Violation::at(
                    &file.path,
                    index + 1,
                    NAME,
                    format!("`{found}` in a library: log through `log` instead"),
                ))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn a_print_in_a_library_is_caught_and_not_in_a_binary_or_a_test() {
        let lib = "mod net;\npub mod cli;\nfn a() { println!(\"x\"); }\nfn b() { log::info!(\"println!\"); }\n\
                   fn c() { dbg!(1); }\n#[cfg(test)]\nmod tests { fn t() { eprintln!(); } }\n";
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", lib),
                ("src/net.rs", "fn send() { eprint!(\"sent\"); }\n"),
                ("src/cli.rs", "fn usage() { println!(\"usage\"); }\n"),
                ("src/main.rs", "mod args;\nfn main() { println!(); }\n"),
                ("src/args.rs", "fn help() { println!(); }\n"),
                (
                    "build.rs",
                    "fn main() { println!(\"cargo::rerun-if-changed=x\"); }\n",
                ),
                ("examples/e.rs", "fn main() { println!(); }\n"),
                ("tests/it.rs", "fn t() { println!(); }\n"),
            ],
        );
        let found: Vec<(String, usize)> = check(&member)
            .into_iter()
            .map(|v| (v.path, v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/a/src/lib.rs".to_owned(), 3),
                ("crates/a/src/lib.rs".to_owned(), 5),
                ("crates/a/src/net.rs".to_owned(), 1),
            ]
        );
    }

    #[test]
    fn only_the_library_roots_cli_module_prints() {
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", "mod panels;\n"),
                ("src/panels.rs", "mod cli;\n"),
                ("src/panels/cli.rs", "fn show() { println!(); }\n"),
            ],
        );
        let found: Vec<String> = check(&member).into_iter().map(|v| v.path).collect();
        assert_eq!(found, ["crates/a/src/panels/cli.rs"]);
    }

    #[test]
    fn a_test_support_crate_prints_as_tests_do() {
        let kit = krate(
            "crates/a-testkit",
            "a-testkit",
            &[("src/lib.rs", "fn kept() { eprintln!(\"kept\"); }\n")],
        );
        assert!(check(&kit).is_empty());
    }
}
