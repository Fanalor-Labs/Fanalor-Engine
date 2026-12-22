//! The New project form laid out headless (egui alone, no GPU) and
//! clicked and typed into as a user would: its name made a package, its
//! Package field, a folder that is there already, its Advanced fold.

mod ui_frames;

use std::sync::Arc;

use fanalor_core::egui;
use fanalor_hub::ui::{Dialog, NewForm};
use fanalor_testkit::scratch_root;
use ui_frames::{
    asked, click, count, frame, has, new_form, new_form_mut, settle, window, Recorded,
};

#[test]
fn the_title_feudo_makes_the_package_feudo_and_create_takes_it() {
    let root = scratch_root();
    let generator = Arc::new(Recorded::default());
    let mut window = window(&root, Arc::clone(&generator));
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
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
    let asked = asked(&mut window, &generator);
    assert_eq!(asked.name, "feudo");
    assert_eq!(asked.title.as_deref(), Some("Feudo"));
    assert_eq!(asked.folder(), root.join("feudo"));
}

#[test]
fn a_name_that_makes_no_package_says_why_beside_it_and_create_does_nothing() {
    let root = scratch_root();
    let generator = Arc::new(Recorded::default());
    let mut window = window(&root, Arc::clone(&generator));
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    let ctx = egui::Context::default();
    for (name, why) in [
        ("2048", "starting with a letter"),
        ("¿?", "no Latin letter (a–z) or digit"),
        ("Игра", "no Latin letter (a–z) or digit"),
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
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_empty());
}

#[test]
fn a_package_typed_under_advanced_stops_following_the_name_until_cleared() {
    let root = scratch_root();
    let generator = Arc::new(Recorded::default());
    let mut window = window(&root, Arc::clone(&generator));
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    new_form_mut(&mut window).name = "Feudo".to_owned();
    let ctx = egui::Context::default();
    click(&ctx, &mut window, "Advanced");

    // The Package field shows `feudo`; typed at its end, it is the user's.
    click(&ctx, &mut window, "feudo");
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    };
    frame(&ctx, &mut window, vec![key(egui::Key::End)]);
    frame(
        &ctx,
        &mut window,
        vec![egui::Event::Text("-rey".to_owned())],
    );
    new_form_mut(&mut window).name = "Игра".to_owned();
    let texts = settle(&ctx, &mut window);
    assert_eq!(new_form(&window).package, "feudo-rey");
    assert!(has(&texts, "package: feudo-rey (typed)"), "{texts:?}");
    assert!(has(&texts, "Advanced (package typed)"), "{texts:?}");

    click(&ctx, &mut window, "Create");
    let asked = asked(&mut window, &generator);
    assert_eq!(asked.name, "feudo-rey");
    assert_eq!(asked.title.as_deref(), Some("Игра"), "the title as typed");

    let mut form = NewForm::new(&root, "v0.6.0");
    form.name = "Mi Juego".to_owned();
    form.package = String::new();
    form.package_typed = true;
    window.open_form(Dialog::New(form));
    settle(&ctx, &mut window);
    assert_eq!(new_form(&window).package, "mi-juego", "cleared, it follows");
    assert!(!new_form(&window).package_typed);
}

#[test]
fn a_package_whose_folder_is_there_says_so_beside_the_name_and_create_does_nothing() {
    let root = scratch_root();
    std::fs::create_dir_all(root.join("feudo")).expect("folder");
    let generator = Arc::new(Recorded::default());
    let mut window = window(&root, Arc::clone(&generator));
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    new_form_mut(&mut window).name = "Feudo".to_owned();
    let ctx = egui::Context::default();
    let texts = settle(&ctx, &mut window);
    let there = format!("{} is there already", root.join("feudo").display());
    assert!(has(&texts, &there), "{texts:?}");
    assert!(!has(&texts, "Made in"));
    click(&ctx, &mut window, "Create");
    assert_eq!(new_form(&window).error, None, "Create is disabled");
    new_form_mut(&mut window).name = "Feudo II".to_owned();
    assert!(has(&settle(&ctx, &mut window), "package: feudo-ii"));
}

#[test]
fn the_engine_checkout_is_folded_under_advanced_and_named_on_the_fold_when_on() {
    let root = scratch_root();
    let mut window = window(&root, Arc::default());
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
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

    click(&ctx, &mut window, "Advanced (local engine on)");
    let texts = settle(&ctx, &mut window);
    assert!(!has(&texts, "local engine checkout"), "folded: {texts:?}");
    assert!(
        has(&texts, "Advanced (local engine on)"),
        "the fold says it: {texts:?}"
    );
}
