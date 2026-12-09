//! The GPU tests' witness, itself tested (stage 164): a test that fails
//! after two shots leaves both as PNGs and a report naming the adapter and
//! holding the captured log — what `tv.rs` and `screenshot.rs` leave CI to
//! upload when they fail.
//!
//! Needs a GPU adapter, as they do: skips without one unless
//! `FANALOR_REQUIRE_GPU=1`.

use std::panic::AssertUnwindSafe;

#[path = "support/session.rs"]
mod session;

const WIDTH: u32 = 64;
const HEIGHT: u32 = 36;

#[test]
fn a_failed_test_leaves_its_two_shots_and_names_its_adapter() {
    let root = fanalor_testkit::scratch_root();
    let folder = root.join("forced");
    // The forced failure is the test's intent: the panic's message and
    // the witness's report stay off a passing run's output (the report is
    // read back from its folder below).
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let ran = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut witness = session::Witness::silent_in("forced", &root);
        let mut session = session::open(session::app(), WIDTH, HEIGHT);
        session.step(1, session::FRAME);
        if session::screenshot(&mut session, &mut witness, "first", WIDTH, HEIGHT).is_none() {
            return;
        }
        session.step(1, session::FRAME);
        session::screenshot(&mut session, &mut witness, "later", WIDTH, HEIGHT);
        panic!("a failure forced to test the witness (expected)");
    }));
    std::panic::set_hook(hook);
    if ran.is_ok() {
        // Skipped: no GPU adapter, said by `session::screenshot`.
        return;
    }

    let mut pngs: Vec<String> = std::fs::read_dir(&folder)
        .expect("the failure wrote its folder")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".png"))
        .collect();
    pngs.sort();
    assert_eq!(pngs, ["first.png", "later.png"]);
    let shot = image::open(folder.join("later.png")).expect("a PNG");
    assert_eq!((shot.width(), shot.height()), (WIDTH, HEIGHT));

    let report = std::fs::read_to_string(folder.join(fanalor_testkit::REPORT_FILE))
        .expect("the report was written");
    let adapters: Vec<&str> = report
        .lines()
        .filter(|line| line.starts_with("adapter: "))
        .collect();
    assert_eq!(adapters.len(), 1, "{report}");
    assert!(adapters[0].contains("driver: "), "{report}");
    // The engine's logger, installed by the witness, captured the device
    // being made (`GpuContext::headless` says which adapter at `info`).
    assert!(report.contains("headless adapter:"), "{report}");
}
