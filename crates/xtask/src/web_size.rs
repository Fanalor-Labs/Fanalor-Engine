//! `cargo xtask web-size`: a web build's wasm, gzipped, held to a budget
//! kept in the tree (stage 164).
//!
//! CI's web job builds the sandbox player (`build.ron`, plain `release` —
//! the job sets `FANALOR_DIST_PROFILE=release`) and runs this on its
//! `game_bg.wasm` against `crates/fanalor-player/web/size-budget.txt`. The
//! size is the wasm compressed at gzip's level 9 — what a host serving it
//! gzipped sends, `gzip -9`'s deflate level — so a growth is judged as a
//! player downloads it. Past the budget the task fails naming both
//! numbers; raising the budget is an edit of that file, made on purpose
//! (docs/WEB.md, "The size budget").

use std::io::Write as _;
use std::path::{Path, PathBuf};

use flate2::write::GzEncoder;
use flate2::Compression;

/// Parses the arguments after `web-size` and checks the wasm they name.
pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut budget = None;
    let mut wasm = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--budget" => {
                budget = Some(PathBuf::from(
                    args.next().ok_or("`--budget` needs a value")?,
                ))
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option `{other}`\n\n{}", crate::usage()))
            }
            other if wasm.is_none() => wasm = Some(PathBuf::from(other)),
            other => return Err(format!("one wasm file only, not `{other}` too")),
        }
    }
    let budget = budget.ok_or(format!(
        "web-size needs --budget FILE\n\n{}",
        crate::usage()
    ))?;
    let wasm = wasm.ok_or(format!("web-size needs a wasm file\n\n{}", crate::usage()))?;
    println!("{}", check(&wasm, &budget)?);
    Ok(())
}

/// Holds `wasm`, gzipped, to the budget in the file `budget`: the line
/// that says it fits, or the error that names how far over it is.
pub fn check(wasm: &Path, budget: &Path) -> Result<String, String> {
    let bytes =
        std::fs::read(wasm).map_err(|e| format!("could not read {}: {e}", wasm.display()))?;
    let text = std::fs::read_to_string(budget)
        .map_err(|e| format!("could not read {}: {e}", budget.display()))?;
    let limit = parse_budget(&text).map_err(|e| format!("{}: {e}", budget.display()))?;
    let size = gzipped_len(&bytes)?;
    verdict(size, limit, bytes.len() as u64).map_err(|over| {
        format!(
            "{}: {over} (the budget is {}; docs/WEB.md, \"The size budget\", says how to raise it)",
            wasm.display(),
            budget.display()
        )
    })
}

/// The budget a budget file holds: its one number, in bytes. Blank lines
/// and lines starting with `#` are comments; anything else is an error,
/// not a guess.
pub fn parse_budget(text: &str) -> Result<u64, String> {
    let mut numbers = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let line = numbers.next().ok_or("no budget in the file")?;
    if let Some(extra) = numbers.next() {
        return Err(format!("one budget only, not `{extra}` too"));
    }
    line.parse()
        .map_err(|_| format!("`{line}` is not a number of bytes"))
}

/// `bytes`, compressed at gzip's level 9, measured.
pub fn gzipped_len(bytes: &[u8]) -> Result<u64, String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(9));
    encoder
        .write_all(bytes)
        .and_then(|()| encoder.finish())
        .map(|compressed| compressed.len() as u64)
        .map_err(|e| format!("could not compress the wasm: {e}"))
}

/// Whether a wasm of `size` gzipped bytes (`raw` before compression) fits
/// `budget`: within it — at it exactly too — the line saying how much room
/// is left; past it, how far over.
pub fn verdict(size: u64, budget: u64, raw: u64) -> Result<String, String> {
    if size > budget {
        return Err(format!(
            "{size} bytes gzipped is over the budget of {budget} by {} bytes",
            size - budget
        ));
    }
    Ok(format!(
        "wasm: {size} bytes gzipped ({raw} raw), within the budget of {budget} ({} bytes to spare)",
        budget - size
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_byte_over_fails_and_exactly_at_passes() {
        assert!(verdict(1_000_001, 1_000_000, 0).is_err());
        assert!(verdict(1_000_000, 1_000_000, 0).is_ok());
        assert!(verdict(999_999, 1_000_000, 0).is_ok());
        let over = verdict(1_000_001, 1_000_000, 0).expect_err("over");
        assert!(
            over.contains("1000001") && over.contains("1000000"),
            "{over}"
        );
    }

    #[test]
    fn a_wasm_file_is_held_to_its_budget_file() {
        let root = fanalor_testkit::scratch_root();
        let wasm = root.join("game_bg.wasm");
        let bytes: Vec<u8> = (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(&wasm, &bytes).expect("written");
        let size = gzipped_len(&bytes).expect("compressed");
        let budget = root.join("size-budget.txt");

        std::fs::write(&budget, format!("# a comment\n\n{size}\n")).expect("written");
        let fits = check(&wasm, &budget).expect("exactly at the budget passes");
        assert!(fits.contains(&format!("{size} bytes gzipped")), "{fits}");

        std::fs::write(&budget, format!("{}\n", size - 1)).expect("written");
        let over = check(&wasm, &budget).expect_err("one byte over fails");
        assert!(
            over.contains(&format!("{size} bytes gzipped"))
                && over.contains(&(size - 1).to_string()),
            "names the size and the budget: {over}"
        );
    }

    #[test]
    fn a_budget_file_holds_one_number() {
        assert_eq!(parse_budget("# bytes\n6884000\n"), Ok(6_884_000));
        assert!(parse_budget("# only a comment\n").is_err());
        assert!(parse_budget("1\n2\n").is_err());
        assert!(parse_budget("6.5 MB\n").is_err());
    }

    #[test]
    fn the_size_is_the_gzipped_size() {
        let zeros = vec![0u8; 100_000];
        let size = gzipped_len(&zeros).expect("compressed");
        assert!(size < 1_000, "{size}");
    }

    #[test]
    fn the_tree_s_budget_file_parses() {
        let file =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fanalor-player/web/size-budget.txt");
        let text = std::fs::read_to_string(&file).expect("the budget is in the tree");
        assert!(parse_budget(&text).is_ok_and(|bytes| bytes > 0));
    }
}
