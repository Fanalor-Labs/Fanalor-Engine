use fanalor_core::egui::epaint::{ClippedShape, Shape};
use fanalor_core::egui::{Color32, Context, Rect};
use fanalor_scene::{Name, Transform3D};

use super::*;

/// One frame of the tree over `world`, answering how many rows egui saw
/// claimed by a new id at a rect an old one held.
///
/// egui (debug builds) compares each pass's widget rects with the last
/// one's and, for a rect whose id changed, logs "changed id between
/// passes" and paints a 2-point red outline over everything — clipped to
/// `Rect::EVERYTHING`, as nothing else is. That outline is what is
/// counted.
fn frame(ctx: &Context, world: &World) -> usize {
    let output = ctx.run_ui(Default::default(), |ui| {
        let mut walk = Walk {
            children: hierarchy::ChildIndex::new(world),
            ..Walk::default()
        };
        let roots = hierarchy::roots(world);
        assert_eq!(
            draw(ui, world, &Selection::default(), roots, &mut walk),
            None
        );
    });
    output.shapes.iter().filter(|s| changed_id(s)).count()
}

fn changed_id(clipped: &ClippedShape) -> bool {
    clipped.clip_rect == Rect::EVERYTHING
        && matches!(&clipped.shape, Shape::Rect(r)
            if r.stroke.color == Color32::RED && r.stroke.width == 2.0)
}

#[test]
fn the_count_sees_an_id_that_changed() {
    let ctx = Context::default();
    let warned: usize = (0..3)
        .map(|pass| {
            let output = ctx.run_ui(Default::default(), |ui| {
                // The same button at the same rect, its id moved on by
                // the running count, as a row was when one above it went.
                // (Alone, it would share its rect with the root `Ui`, whose
                // id stays: egui does not warn then.)
                let _ = ui.button("Hierarchy");
                ui.skip_ahead_auto_ids(pass);
                let _ = ui.button("Cube");
            });
            output.shapes.iter().filter(|s| changed_id(s)).count()
        })
        .sum();
    assert_eq!(warned, 2, "one per pass after the first");
}

/// [`frame`] a few times, as the editor redraws after an edit.
fn settle(ctx: &Context, world: &World) -> usize {
    (0..3).map(|_| frame(ctx, world)).sum()
}

/// An entity named as every other: rows of one width, as a run of
/// Create ▸ 3D ▸ Cube makes, are where a rect is most often reclaimed.
fn cube(world: &mut World) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new("Cube"));
    world.insert(entity, Transform3D::default());
    entity
}

#[test]
fn rows_keep_their_ids_over_spawn_despawn_and_reparent() {
    let ctx = Context::default();
    let mut world = World::new();
    let a = cube(&mut world);
    let b = cube(&mut world);
    let c = cube(&mut world);
    let d = cube(&mut world);
    for _ in 0..2 {
        let child = cube(&mut world);
        hierarchy::set_parent(&mut world, child, a).expect("3D under 3D");
    }
    assert_eq!(settle(&ctx, &world), 0, "a still tree");

    let mut warned = Vec::new();
    // Spawn a root.
    cube(&mut world);
    warned.push(settle(&ctx, &world));
    // Spawn a child under a root that had none.
    let b1 = cube(&mut world);
    hierarchy::set_parent(&mut world, b1, b).expect("3D under 3D");
    warned.push(settle(&ctx, &world));
    // Despawn it.
    world.despawn(b1);
    warned.push(settle(&ctx, &world));
    // Reparent a root under one above it.
    hierarchy::set_parent(&mut world, c, a).expect("3D under 3D");
    warned.push(settle(&ctx, &world));
    // Reparent that tree under a root below it.
    hierarchy::set_parent(&mut world, a, d).expect("3D under 3D");
    warned.push(settle(&ctx, &world));

    assert_eq!(warned, [0; 5], "rects whose id changed, per change");
}

#[test]
fn a_ragdoll_s_parts_are_never_listed() {
    let mut world = World::new();
    let model = cube(&mut world);
    let part = cube(&mut world);
    world.insert(
        part,
        fanalor_scene::RagdollPart3D {
            owner: model,
            joint: model,
            offset: fanalor_render::glam::Vec3::ZERO,
            rotation: fanalor_render::glam::Quat::IDENTITY,
            local: Transform3D::default(),
        },
    );
    assert_eq!(hierarchy::roots(&world), vec![model]);
    assert_eq!(unreachable(&world, &HashSet::new()), vec![model]);
}
