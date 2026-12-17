//! A ragdoll's switch, root, start-speed cap and the line saying why it
//! would not fall (stage 177a); its bones' rows and the Create ragdoll
//! button (177b). The button is offered on a `Skin3D` or a model's root
//! with a skin under it: it sizes a body for every joint from where the
//! skeleton was authored ([`fanalor_scene::ragdoll3d::create`]).

mod bones;
mod link;

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{children_of, MAX_DEPTH};
use fanalor_scene::ragdoll3d::problem;
use fanalor_scene::{Ragdoll3D, Skin3D};

use super::active;

const EDIT: &str = "Edit ragdoll";

/// The undo entry a Create ragdoll is.
pub(super) const CREATE: &str = "Create ragdoll";

/// What the section did this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Asked {
    /// What to call the edit it is in the middle of, if any.
    pub(super) claim: Option<&'static str>,
    /// Create ragdoll was pressed: each selected entity's is made from its
    /// own skin, by the caller.
    pub(super) create: bool,
}

/// The ragdoll's section, if `entity` has one; the Create ragdoll button,
/// if it has one or could — greyed while `playing`, when the joints stand
/// where the game moved them rather than as authored.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity, playing: bool) -> Asked {
    let mut asked = Asked::default();
    let creatable = could_create(world, entity);
    if world.get::<Ragdoll3D>(entity).is_none() {
        if creatable {
            ui.separator();
            asked.create = create_button(ui, "Create ragdoll", playing);
            refusal(ui, entity);
        }
        return asked;
    }
    let said = problem(world, entity);
    let Some(ragdoll) = world.get_mut::<Ragdoll3D>(entity) else {
        return asked;
    };
    let mut claim = None;
    ui.separator();
    ui.label(RichText::new("Ragdoll 3D").strong())
        .on_hover_text(
            "bodies the physics drops this model's joints with, while on and the game runs",
        );
    egui::Grid::new("ragdoll_3d").num_columns(2).show(ui, |ui| {
        ui.label("");
        if ui
            .checkbox(&mut ragdoll.active, "on")
            .on_hover_text(
                "falls the frame it turns on, only while the game runs; \
                 the clips pose it again when off",
            )
            .changed()
        {
            claim = Some(EDIT);
        }
        ui.end_row();
        ui.label("root")
            .on_hover_text("how many parents up from this entity the bones' paths start");
        let response = ui.add(DragValue::new(&mut ragdoll.root).range(0..=MAX_DEPTH));
        claim = claim.or(active(&response, EDIT));
        ui.end_row();
        ui.label("max start speed").on_hover_text(
            "m/s: a joint moving faster than this at the switch was teleported, \
             and the ragdoll starts at rest",
        );
        let response = ui.add(
            DragValue::new(&mut ragdoll.max_start_speed)
                .range(0.0..=f32::MAX)
                .speed(0.5)
                .suffix(" m/s"),
        );
        claim = claim.or(active(&response, EDIT));
        ui.end_row();
    });
    if let Some(problem) = said {
        ui.label(RichText::new(format!("would not fall: {}", problem.describe())).weak());
    }
    claim = claim.or(bones::show(ui, ragdoll));
    if creatable {
        asked.create = create_button(ui, "Create ragdoll again", playing);
        refusal(ui, entity);
    }
    asked.claim = claim;
    asked
}

/// The button; whether it was pressed.
fn create_button(ui: &mut Ui, text: &str, playing: bool) -> bool {
    ui.add_enabled(!playing, egui::Button::new(text))
        .on_hover_text(
            "a body for every joint of the skin, sized from the skeleton as authored: \
             boxes for the pelvis and the chest, a sphere for the head, a capsule down \
             every other bone; balls of 45° and 30° of twist between them",
        )
        .on_disabled_hover_text("stop first: Create reads the skeleton as authored")
        .clicked()
}

/// Where the last Create's refusal on `entity` is kept, for the section to
/// show under its button.
fn refusal_id(entity: Entity) -> egui::Id {
    egui::Id::new(("ragdoll3d_refused", entity))
}

/// Keeps why Create made nothing on `entity`, or forgets it once it made
/// one.
pub(super) fn remember(ui: &Ui, entity: Entity, refused: Option<String>) {
    ui.ctx().data_mut(|data| match refused {
        Some(why) => {
            data.insert_temp(refusal_id(entity), why);
        }
        None => data.remove::<String>(refusal_id(entity)),
    });
}

/// Why the last Create on `entity` made nothing, under its button.
fn refusal(ui: &mut Ui, entity: Entity) {
    let why = ui
        .ctx()
        .data(|data| data.get_temp::<String>(refusal_id(entity)));
    if let Some(why) = why {
        ui.label(RichText::new(why).color(ui.visuals().warn_fg_color));
    }
}

/// Whether Create ragdoll can be asked of `entity`: it holds a skin, or
/// something under it does — a model's root. Stops at the first skin.
pub(super) fn could_create(world: &World, entity: Entity) -> bool {
    let mut stack = vec![entity];
    let mut seen = 0;
    while let Some(at) = stack.pop() {
        if world.get::<Skin3D>(at).is_some() {
            return true;
        }
        seen += 1;
        if seen > MAX_SEEN {
            return false;
        }
        stack.extend(children_of(world, at));
    }
    false
}

/// The most entities [`could_create`] looks through under one: a model
/// far bigger than any character, so a level's root selected costs a
/// bounded walk each frame.
const MAX_SEEN: usize = 4096;

/// Create ragdoll on `entity`: its [`Ragdoll3D`] made from its skin, and
/// whether it was. One that cannot be made says why in the log.
pub(crate) fn create(world: &mut World, entity: Entity) -> Result<(), String> {
    let ragdoll = fanalor_scene::ragdoll3d::create(world, entity).map_err(|refused| {
        let why = format!("Create ragdoll made nothing: {}", refused.describe());
        log::warn!("{why}");
        why
    })?;
    world.insert(entity, ragdoll);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::hierarchy::set_parent;
    use fanalor_scene::ragdoll3d::RagdollProblem3D;
    use fanalor_scene::{ColliderShape3D, Name, SceneId, Transform3D};

    fn draw(world: &mut World, entity: Entity) -> Asked {
        let ctx = egui::Context::default();
        let mut asked = Asked::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            asked = show(ui, world, entity, false);
        });
        asked
    }

    #[test]
    fn a_ragdoll_with_no_bones_is_shown_with_its_problem_and_left_as_it_was() {
        let mut world = World::new();
        let model = world.spawn();
        world.insert(model, Ragdoll3D::default());
        assert_eq!(problem(&world, model), Some(RagdollProblem3D::NoBones));
        assert_eq!(draw(&mut world, model), Asked::default());
        assert_eq!(world.get::<Ragdoll3D>(model), Some(&Ragdoll3D::default()));
        // Nothing to show on an entity without one.
        let bare = world.spawn();
        assert_eq!(draw(&mut world, bare), Asked::default());
    }

    #[test]
    fn create_on_a_model_root_makes_its_ragdoll_and_on_a_bare_entity_nothing() {
        let mut world = World::new();
        let node = |world: &mut World, name: &str, parent: Option<Entity>, at: Vec3| {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            world.insert(entity, Name::new(name));
            world.insert(entity, Transform3D::from_translation(at));
            if let Some(parent) = parent {
                set_parent(world, entity, parent).expect("a plain reparent");
            }
            entity
        };
        let model = node(&mut world, "Model", None, Vec3::ZERO);
        let hips = node(&mut world, "Hips", Some(model), Vec3::Y);
        let spine = node(&mut world, "Spine", Some(hips), Vec3::new(0.0, 0.1, 0.0));
        node(&mut world, "Head", Some(spine), Vec3::new(0.0, 0.4, 0.0));
        let mesh = node(&mut world, "Mesh", Some(model), Vec3::ZERO);
        world.insert(
            mesh,
            Skin3D {
                root: 1,
                joints: ["Hips", "Hips/Spine", "Hips/Spine/Head"]
                    .map(String::from)
                    .into(),
                inverse_binds: Vec::new(),
            },
        );
        assert!(could_create(&world, model) && could_create(&world, mesh));
        let bare = node(&mut world, "Bare", None, Vec3::ZERO);
        assert!(!could_create(&world, bare));
        assert!(create(&mut world, bare).is_err());
        assert!(world.get::<Ragdoll3D>(bare).is_none());

        create(&mut world, model).expect("made");
        let made = world.get::<Ragdoll3D>(model).expect("made");
        // A box at the hips; the head is the spine's sphere, out to the
        // end bone, which gets none (no arms branch off: no chest).
        let kinds: Vec<_> = made.bones.iter().map(|b| b.shape.kind()).collect();
        assert_eq!(kinds, ["Box", "Sphere"]);
        assert_eq!(made.bones[0].joint, "Hips");
        assert_eq!(made.bones[1].joint, "Hips/Spine");
        let ColliderShape3D::Sphere { radius } = made.bones[1].shape else {
            panic!("a sphere");
        };
        assert!((radius - 0.15).abs() < 1e-6, "{radius}");
        // Drawn, it offers making it again; nothing pressed, nothing asked.
        assert_eq!(draw(&mut world, model), Asked::default());
    }
}
