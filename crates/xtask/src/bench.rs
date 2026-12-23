//! `cargo xtask bench`: the benchmark suite (`crates/fanalor-bench`), built
//! with the `bench` profile, run, and compared with an earlier run.
//!
//! The `bench` profile (the root `Cargo.toml`) is release with thin LTO and
//! one codegen unit: how the compiler splits the crates into units stops
//! moving a benchmark (stage 173b,
//! docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md). It lands in
//! `target/release`, as cargo puts every `bench` build — the same folder
//! as `--release`, so switching between the two rebuilds what they share.
//! It is built with [`rustflags`] added to the caller's flags: every
//! function on a 64-byte boundary, so a change elsewhere in the binary
//! cannot move a benchmark's unchanged hot loop within its cache line
//! (docs/decisions/d160-bench-builds-align-every-function-to-a-cache-line.md).
//!
//! A front for the `fanalor-bench` binary rather than a copy of it: the
//! suite, the JSON and the comparer are that crate's, and CI runs the
//! binary directly because it builds two of them, the base's and the
//! head's (stage 107,
//! docs/decisions/d150-benchmarks-are-an-in-house-harness-compared-base.md).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The profile the suite is built with, as the root manifest's
/// `[profile.bench]` spells it.
pub const PROFILE: &str = "bench";

/// What a bench build adds to the compiler's flags: every function starts
/// on a 64-byte boundary (LLVM's `align-all-functions`, as a power of two),
/// not the 16 it would. Under one codegen unit and LTO any change to the
/// binary shifts every function after it, and a hot loop whose code was
/// byte for byte the same ran 16–24 % slower on CI's runners from where it
/// fell in its cache line (d160). A file, not a constant here, so CI's
/// bench job reads the same flags for both sides without building xtask.
pub fn rustflags() -> &'static str {
    include_str!("../../fanalor-bench/rustflags.txt").trim()
}

/// Parses the arguments after `bench`, runs the suite, and compares.
pub fn run(mut args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
    let mut save = None;
    let mut bases = Vec::new();
    let mut threshold = None;
    let mut passed: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "--save" => save = Some(absolute(value()?)?),
            "--compare" => bases.push(absolute(value()?)?),
            "--threshold" => threshold = Some(value()?),
            "--filter" | "--runs" => {
                let value = value()?;
                passed.extend([arg, value]);
            }
            "--quick" => passed.push(arg),
            other => return Err(format!("unknown option `{other}`\n\n{}", crate::usage())),
        }
    }
    if threshold.is_some() && bases.is_empty() {
        return Err("`--threshold` is for a `--compare`".to_owned());
    }
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.join("target"));
    let save = save.unwrap_or_else(|| target.join("bench").join("latest.json"));

    let mut run = vec!["run".to_owned(), "--out".to_owned(), display(&save)];
    run.extend(passed);
    if !bench(workspace, &run)?.success() {
        return Err("the benchmark run failed".to_owned());
    }
    if bases.is_empty() {
        return Ok(());
    }

    let mut compare = vec!["compare".to_owned()];
    for base in &bases {
        compare.extend(["--base".to_owned(), display(base)]);
    }
    compare.extend(["--head".to_owned(), display(&save)]);
    if let Some(threshold) = threshold {
        compare.extend(["--threshold".to_owned(), threshold]);
    }
    let status = bench(workspace, &compare)?;
    match status.code() {
        Some(0) => Ok(()),
        Some(2) => Err("the runs could not be compared".to_owned()),
        _ => Err("benchmarks regressed".to_owned()),
    }
}

/// `fanalor-bench` with `args`, built with [`PROFILE`] and [`rustflags`]
/// first — a debug build's numbers are the compiler's settings, not the
/// engine.
fn bench(workspace: &Path, args: &[String]) -> Result<std::process::ExitStatus, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let (flags_var, flags) = with_bench_flags(
        std::env::var("CARGO_ENCODED_RUSTFLAGS").ok(),
        std::env::var("RUSTFLAGS").ok(),
    );
    Command::new(cargo)
        .env(flags_var, flags)
        .arg("run")
        .arg("--manifest-path")
        .arg(workspace.join("Cargo.toml"))
        .args([
            "--profile",
            PROFILE,
            "--quiet",
            "--package",
            "fanalor-bench",
            "--",
        ])
        .args(args)
        .status()
        .map_err(|e| format!("could not run cargo: {e}"))
}

/// The variable and value that add [`rustflags`] to the flags the caller
/// set, `encoded` and `plain` being its `CARGO_ENCODED_RUSTFLAGS` and
/// `RUSTFLAGS`. Cargo reads the encoded one first, even empty, and then
/// the plain one, so whichever it would read is the one extended: CI's
/// `-D warnings` stays. Either replaces a cargo config's `build.rustflags`,
/// as setting `RUSTFLAGS` by hand always does.
fn with_bench_flags(encoded: Option<String>, plain: Option<String>) -> (&'static str, String) {
    match (encoded, plain) {
        (Some(encoded), _) => {
            let ours = rustflags().split_whitespace();
            let all: Vec<&str> = encoded
                .split('\x1f')
                .filter(|flag| !flag.is_empty())
                .chain(ours)
                .collect();
            ("CARGO_ENCODED_RUSTFLAGS", all.join("\x1f"))
        }
        (None, Some(plain)) if !plain.trim().is_empty() => {
            ("RUSTFLAGS", format!("{} {}", plain.trim(), rustflags()))
        }
        (None, _) => ("RUSTFLAGS", rustflags().to_owned()),
    }
}

/// `path` against the directory `cargo xtask` was typed in: the child runs
/// there too, but saying so leaves nothing to chance.
fn absolute(path: String) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if path.is_absolute() {
        return Ok(path);
    }
    std::env::current_dir()
        .map(|dir| dir.join(path))
        .map_err(|e| format!("no working directory: {e}"))
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_file_is_one_line_of_flags() {
        assert!(rustflags().contains("align-all-functions"));
        assert!(!rustflags().contains('\n'));
    }

    #[test]
    fn bench_flags_alone_when_the_caller_sets_none() {
        let alone = ("RUSTFLAGS", rustflags().to_owned());
        assert_eq!(with_bench_flags(None, None), alone);
        assert_eq!(with_bench_flags(None, Some("  ".to_owned())), alone);
    }

    #[test]
    fn bench_flags_follow_the_callers_rustflags() {
        let (var, flags) = with_bench_flags(None, Some("-D warnings".to_owned()));
        assert_eq!(var, "RUSTFLAGS");
        assert_eq!(flags, format!("-D warnings {}", rustflags()));
    }

    #[test]
    fn bench_flags_extend_the_encoded_flags_cargo_reads_first() {
        let (var, flags) = with_bench_flags(
            Some("-D\x1fwarnings".to_owned()),
            Some("ignored by cargo".to_owned()),
        );
        assert_eq!(var, "CARGO_ENCODED_RUSTFLAGS");
        let flags: Vec<&str> = flags.split('\x1f').collect();
        assert_eq!(
            flags,
            ["-D", "warnings", "-C", "llvm-args=-align-all-functions=6"]
        );
        // Set but empty is still the one cargo reads.
        let (var, flags) = with_bench_flags(Some(String::new()), None);
        assert_eq!(var, "CARGO_ENCODED_RUSTFLAGS");
        assert_eq!(flags, "-C\x1fllvm-args=-align-all-functions=6");
    }
}
