//! What the window tests share: a Hub that builds nothing, frames laid
//! out with egui alone (no GPU), and a pointer's clicks.

// Each test file uses its own part of the helpers.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use fanalor_core::egui::{self, pos2, Pos2, Rect, Shape};
use fanalor_hub::generator::{Dimension, EngineTemplate, Generator, NewProject};
use fanalor_hub::hub::Hub;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::picker::{FolderPicker, Picked};
use fanalor_hub::toolchain::Toolchain;
use fanalor_hub::ui::{Dialog, HubWindow, NewForm};

const WIDTH: f32 = 1100.0;
const HEIGHT: f32 = 680.0;

/// The engine's template's names, writing nothing: what it was asked to
/// make is kept.
#[derive(Default)]
pub struct Recorded(pub Mutex<Vec<NewProject>>);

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
pub fn hub(root: &Path, generator: Arc<Recorded>) -> Hub {
    hub_with(root, generator)
}

/// [`hub`], over any generator.
pub fn hub_with(root: &Path, generator: Arc<dyn Generator>) -> Hub {
    let toolchain = Ok(Toolchain {
        cargo: root.join("no-cargo"),
        rustup: None,
    });
    Hub::with(HubPaths::at(root.join("hub")), toolchain, generator)
}

/// Lays `window` out in `ctx` with `events`; every text drawn and where.
pub fn frame(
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
pub const SETTLE: usize = 10;

/// [`SETTLE`] frames.
pub fn settle(ctx: &egui::Context, window: &mut HubWindow) -> Vec<(String, Rect)> {
    let mut texts = Vec::new();
    for _ in 0..SETTLE {
        texts = frame(ctx, window, Vec::new());
    }
    texts
}

pub fn has(texts: &[(String, Rect)], wanted: &str) -> bool {
    texts.iter().any(|(text, _)| text.contains(wanted))
}

/// Clicks the text `label` as a pointer does: pressed on one frame,
/// released on the next.
pub fn click(ctx: &egui::Context, window: &mut HubWindow, label: &str) {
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

pub fn new_form(window: &HubWindow) -> &NewForm {
    match &window.dialog {
        Dialog::New(form) => form,
        other => panic!("not the New project form: {other:?}"),
    }
}

pub fn new_form_mut(window: &mut HubWindow) -> &mut NewForm {
    match &mut window.dialog {
        Dialog::New(form) => form,
        other => panic!("not the New project form: {other:?}"),
    }
}

pub fn count(texts: &[(String, Rect)], wanted: &str) -> usize {
    texts.iter().filter(|(text, _)| text == wanted).count()
}

/// A folder dialog no test of the name may open.
pub struct NoDialog;

impl FolderPicker for NoDialog {
    fn pick(&self, _: &str, _: Option<&Path>) -> Picked {
        panic!("this test opens no folder dialog");
    }
}

/// The window over [`hub`], its Browse… a [`NoDialog`].
pub fn window(root: &Path, generator: Arc<Recorded>) -> HubWindow {
    HubWindow::with_picker(hub(root, generator), Arc::new(NoDialog))
}

/// What `generator` was asked to make, once the Hub's job has asked it:
/// polled for at most 10 s.
pub fn asked(window: &mut HubWindow, generator: &Recorded) -> NewProject {
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        window.hub.poll();
        if let Some(asked) = generator
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first()
        {
            return asked.clone();
        }
        assert!(
            std::time::Instant::now() < limit,
            "the generator was asked within 10 s"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
