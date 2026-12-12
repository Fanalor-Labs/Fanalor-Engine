//! The site's own check (`website/check.py`: shared-link tags, languages,
//! links that resolve), run with Python as CI and the site's README run it.

use std::process::Command;

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use super::rules::Script;

/// The Python interpreters tried, in order: the first that starts runs the
/// script. Windows installs `python`; elsewhere it is `python3`.
const PYTHONS: &[&str] = if cfg!(windows) {
    &["python", "python3", "py"]
} else {
    &["python3", "python"]
};

/// Runs `script` from the root with Python in isolated mode: a pass, or a
/// failure carrying its output. No Python is a failure, not a skip.
pub fn check(repo: &Repo, script: &Script) -> Vec<Finding> {
    let at = Some(At::file(&script.script));
    if !repo.is_file(&script.script) {
        return vec![Finding::fail(Section::Website, at, "no such script")];
    }
    for python in PYTHONS {
        let output = Command::new(python)
            .arg("-I")
            .arg(&script.script)
            .args(&script.args)
            .current_dir(repo.root())
            .output();
        let Ok(output) = output else {
            continue;
        };
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
        let (stdout, stderr) = (said(&output.stdout), said(&output.stderr));
        let shown = format!("{python} -I {} {}", script.script, script.args.join(" "));
        return vec![if output.status.success() {
            Finding::pass(Section::Website, at, format!("`{shown}`: {stdout}"))
        } else {
            let mut message = format!("`{shown}` failed ({})", output.status);
            for line in stderr.lines().chain(stdout.lines()) {
                message.push_str(&format!("\n          {line}"));
            }
            Finding::fail(Section::Website, at, message)
        }];
    }
    vec![Finding::fail(
        Section::Website,
        at,
        format!("no Python to run it ({} tried)", PYTHONS.join(", ")),
    )]
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Fake;
    use super::*;

    fn script(fake: &Fake, body: &str) -> Script {
        fake.write("website/check.py", body);
        Script {
            script: "website/check.py".into(),
            args: vec!["website".into()],
        }
    }

    #[test]
    fn a_passing_script_passes_with_what_it_said() {
        let fake = Fake::create();
        let script = script(&fake, "import sys\nprint('5 pages ok in', sys.argv[1])\n");
        let found = check(&fake.repo(), &script);
        assert!(found[0].pass, "{found:#?}");
        assert!(
            found[0].message.ends_with("5 pages ok in website"),
            "{found:#?}"
        );
    }

    #[test]
    fn a_failing_script_fails_with_its_errors_and_a_missing_one_fails() {
        let fake = Fake::create();
        let failing = script(
            &fake,
            "import sys\nprint('a.html: bad link', file=sys.stderr)\nsys.exit(1)\n",
        );
        let found = check(&fake.repo(), &failing);
        assert!(!found[0].pass, "{found:#?}");
        assert!(found[0].message.contains("a.html: bad link"), "{found:#?}");
        fake.remove("website/check.py");
        assert!(!check(&fake.repo(), &failing)[0].pass);
    }
}
