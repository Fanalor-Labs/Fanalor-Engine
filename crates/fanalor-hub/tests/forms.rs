//! The forms laid out headless (egui alone, no GPU) and clicked as a
//! pointer would: the New project form's name, its Advanced fold, and the
//! Browse… buttons, their folder dialog a stand-in.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fanalor_core::egui::{self, pos2, Pos2, Rect, Shape};
use fanalor_hub::generator::{Dimension, EngineTemplate, Generator, NewProject};
use fanalor_hub::hub::Hub;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::picker::{FolderPicker, Picked};
use fanalor_hub::toolchain::Toolchain;
use fanalor_hub::ui::{AddForm, Dialog, FolderField, HubWindow, NewForm};
use fanalor_testkit::scratch_root;

const WIDTH: f32 = 1100.0;
const HEIGHT: f32 = 680.0;

/// The engine's template's names, writing nothing: what it was asked to
/// make is kept.
#[derive(Default)]
struct Recorded(Mutex<Vec<NewProject>>);

impl Generator for Recorded {
    fn check_name(&self, name: &str, dimension: Dimension) -> Result<(), String> {
        EngineTemplate.check_name(name, dimension)
    }

    fn generate(&self, request: &NewProject) -> Result<PathBuf, String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        Err("a stand-in writes nothing".to_owned())
    }
}

/// A Hub whose `cargo` is never run: the stand-in makes no project to
/// build.
fn hub(root: &Path, generator: Arc<Recorded>) -> Hub {
    let toolchain = Ok(Toolchain {
        cargo: root.join("no-cargo"),
        rustup: None,
    });
    Hub::with(HubPaths::at(root.join("hub")), toolchain, generator)
}

/// Lays `window` out in `ctx` with `events`; every text drawn and where.
fn frame(
    ctx: &egui::Context,
    window: &mut HubWindow,
    events: Vec<egui::Event>,
) -> Vec<(String, Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(WIDTH, HEIGHT))),
        events,
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| window.show(ui));
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts);
    }
    texts
}

fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
        Shape::Text(text) => out.push((
            text.galley.text().to_owned(),
            text.galley.rect.translate(text.pos.to_vec2()),
        )),
        _ => {}
    }
}

/// Frames laid out before one is read or clicked: a window's size, and
/// the areas its widgets take clicks in, settle over the first few (with
/// 3, a click on the right half of Browse… was not taken).
const SETTLE: usize = 10;

/// [`SETTLE`] frames.
fn settle(ctx: &egui::Context, window: &mut HubWindow) -> Vec<(String, Rect)> {
    let mut texts = Vec::new();
    for _ in 0..SETTLE {
        texts = frame(ctx, window, Vec::new());
    }
    texts
}

fn has(texts: &[(String, Rect)], wanted: &str) -> bool {
    texts.iter().any(|(text, _)| text.contains(wanted))
}

/// Clicks the text `label` as a pointer does: pressed on one frame,
/// released on the next.
fn click(ctx: &egui::Context, window: &mut HubWindow, label: &str) {
    let texts = settle(ctx, window);
    let at = texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("no {label:?} drawn: {texts:?}"));
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    frame(
        ctx,
        window,
        vec![egui::Event::PointerMoved(at), button(true)],
    );
    frame(ctx, window, vec![button(false)]);
}

fn new_form(window: &HubWindow) -> &NewForm {
    match &window.dialog {
        Dialog::New(form) => form,
        other => panic!("not the New project form: {other:?}"),
    }
}

fn new_form_mut(window: &mut HubWindow) -> &mut NewForm {
    match &mut window.dialog {
        Dialog::New(form) => form,
        other => panic!("not the New project form: {other:?}"),
    }
}

#[test]
fn the_title_feudo_makes_the_package_feudo_and_create_takes_it() {
    let root = scratch_root();
    let generator = Arc::new(Recorded::default());
    let mut window = HubWindow::new(hub(&root, Arc::clone(&generator)));
    window.dialog = Dialog::New(NewForm::new(&root, "v0.6.0"));
    new_form_mut(&mut window).name = "Feudo".to_owned();
    let ctx = egui::Context::default();

    let texts = settle(&ctx, &mut window);
    assert!(has(&texts, "package: feudo"), "{texts:?}");
    click(&ctx, &mut window, "Create");

    assert!(
        matches!(window.dialog, Dialog::None),
        "Create took the name, the form closed: {:?}",
        window.dialog
    );
    let limit = Instant::now() + Duration::from_secs(10);
    let asked = loop {
        window.hub.poll();
        let asked = generator.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(asked) = asked.first() {
            break asked.clone();
        }
        drop(asked);
        assert!(Instant::now() < limit, "the generator asked within 10 s");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(asked.name, "feudo");
    assert_eq!(asked.title.as_deref(), Some("Feudo"));
    assert_eq!(asked.folder(), root.join("feudo"));
}

#[test]
fn a_name_that_makes_no_package_says_why_beside_it_and_create_does_nothing() {
    let root = scratch_root();
    let generator = Arc::new(Recorded::default());
    let mut window = HubWindow::new(hub(&root, Arc::clone(&generator)));
    window.dialog = Dialog::New(NewForm::new(&root, "v0.6.0"));
    let ctx = egui::Context::default();
    for (name, why) in [
        ("2048", "starting with a letter"),
        ("¿?", "no letter or digit"),
    ] {
        new_form_mut(&mut window).name = name.to_owned();
        let texts = settle(&ctx, &mut window);
        assert!(has(&texts, why), "{name:?}: {texts:?}");
        assert!(!has(&texts, "Made in"), "{name:?}: no folder to make");
        click(&ctx, &mut window, "Create");
        assert_eq!(
            new_form(&window).error,
            None,
            "{name:?}: Create is disabled, nothing refused"
        );
    }
    window.hub.poll();
    assert!(generator
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_empty());
}

#[test]
fn the_engine_checkout_is_folded_under_advanced_with_what_it_is_for() {
    let root = scratch_root();
    let mut window = HubWindow::new(hub(&root, Arc::default()));
    window.dialog = Dialog::New(NewForm::new(&root, "v0.6.0"));
    let ctx = egui::Context::default();

    let texts = settle(&ctx, &mut window);
    assert!(has(&texts, "Advanced"), "{texts:?}");
    assert!(!has(&texts, "local engine checkout"), "folded: {texts:?}");
    assert_eq!(count(&texts, "Browse…"), 1, "the folder's only");

    click(&ctx, &mut window, "Advanced");
    let texts = settle(&ctx, &mut window);
    assert!(has(&texts, "local engine checkout"), "{texts:?}");
    assert!(has(&texts, "changing the engine itself"), "{texts:?}");
    assert!(!new_form(&window).local_engine, "off until ticked");

    click(
        &ctx,
        &mut window,
        "Use a local engine checkout instead (engine work)",
    );
    let texts = settle(&ctx, &mut window);
    assert!(new_form(&window).local_engine);
    assert_eq!(count(&texts, "Browse…"), 2, "and the checkout's: {texts:?}");
}

fn count(texts: &[(String, Rect)], wanted: &str) -> usize {
    texts.iter().filter(|(text, _)| text == wanted).count()
}

/// Answers each pick with the next of its answers, after `wait`.
struct StandIn {
    answers: Mutex<Vec<Picked>>,
    wait: Duration,
}

impl StandIn {
    fn new(answers: Vec<Picked>, wait: Duration) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers),
            wait,
        })
    }
}

impl FolderPicker for StandIn {
    fn pick(&self, _: &str, _: Option<&Path>) -> Picked {
        std::thread::sleep(self.wait);
        self.answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(0)
    }
}

/// Draws frames until the dialog's answer is taken, at most 5 s.
fn until_answered(ctx: &egui::Context, window: &mut HubWindow) -> Vec<(String, Rect)> {
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        frame(ctx, window, Vec::new());
        if window.browsing().is_none() {
            return frame(ctx, window, Vec::new());
        }
        assert!(Instant::now() < limit, "answered within 5 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn browse_fills_the_folder_on_a_later_frame_and_says_when_no_dialog_opened() {
    let root = scratch_root();
    let chosen = root.join("Proyectos");
    let picker = StandIn::new(
        vec![
            Picked::Chosen(chosen.clone()),
            Picked::Cancelled,
            Picked::Unavailable("no dialog here".to_owned()),
            Picked::Chosen(root.join("project")),
        ],
        Duration::from_millis(150),
    );
    let mut window = HubWindow::with_picker(hub(&root, Arc::default()), picker);
    window.dialog = Dialog::New(NewForm::new(&root, "v0.6.0"));
    let ctx = egui::Context::default();

    click(&ctx, &mut window, "Browse…");
    assert_eq!(window.browsing(), Some(FolderField::NewParent));
    let before = new_form(&window).parent.clone();
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(new_form(&window).parent, before, "not answered yet");
    window.browse(FolderField::NewEngine);
    assert_eq!(
        window.browsing(),
        Some(FolderField::NewParent),
        "one dialog at a time"
    );
    until_answered(&ctx, &mut window);
    assert_eq!(new_form(&window).parent, chosen.display().to_string());

    window.browse(FolderField::NewParent);
    until_answered(&ctx, &mut window);
    assert_eq!(
        new_form(&window).parent,
        chosen.display().to_string(),
        "a cancel leaves it"
    );
    assert_eq!(window.browse_note(FolderField::NewParent), None);

    window.browse(FolderField::NewParent);
    let texts = until_answered(&ctx, &mut window);
    assert_eq!(
        window.browse_note(FolderField::NewParent),
        Some("no dialog here")
    );
    assert!(has(&texts, "no dialog here"), "said: {texts:?}");
    assert_eq!(new_form(&window).parent, chosen.display().to_string());

    // A form closed while its dialog is open is not reopened by it.
    window.dialog = Dialog::Add(AddForm::default());
    window.browse(FolderField::NewParent);
    window.dialog = Dialog::None;
    until_answered(&ctx, &mut window);
    assert!(matches!(window.dialog, Dialog::None));
}

#[test]
fn browse_fills_add_existing_s_folder() {
    let root = scratch_root();
    let picker = StandIn::new(
        vec![Picked::Chosen(root.join("cloned"))],
        Duration::from_millis(50),
    );
    let mut window = HubWindow::with_picker(hub(&root, Arc::default()), picker);
    window.dialog = Dialog::Add(AddForm::default());
    let ctx = egui::Context::default();
    click(&ctx, &mut window, "Browse…");
    until_answered(&ctx, &mut window);
    let Dialog::Add(form) = &window.dialog else {
        panic!("the Add form stays open");
    };
    assert_eq!(form.folder, root.join("cloned").display().to_string());
}
