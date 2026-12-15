//! Each pointer's hover and held buttons, turned into events frame by
//! frame as its ray meets pickables.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};
use fanalor_physics3d::query3d::{self, RayHit3D};
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_scene::{Camera3D, Collider3D, Name, Pickable, QueryFilter, Transform3D};
use winit::event::MouseButton;

use super::event::{PointerEvent3D, PointerEventKind, PointerId};
use super::sample::Sample;

/// The pointers over the 3D world: what each is over, and how their rays
/// look — read and set from a tick as
/// [`Tick::pointer_3d`](crate::Tick::pointer_3d).
///
/// A ray finds what [`filter`](Self::filter) admits — every solid
/// collider on every layer by default, sensors left out — up to
/// [`reach`](Self::reach) metres, 1000 by default; the nearest it meets
/// stops it, marked [`Pickable`] or not, as a wall hides what is behind
/// it. A change is read by the next frame's rays: they are cast before
/// the tick.
#[derive(Debug, Clone)]
pub struct Pointer3D {
    filter: QueryFilter,
    reach: f32,
    pointers: Vec<Tracked>,
    /// Pickables said to pick nothing, each said once while it lives.
    warned: HashSet<Entity>,
}

/// One pointer's state between frames.
#[derive(Debug, Clone)]
struct Tracked {
    pointer: PointerId,
    /// The pickable it is over, and where its ray last met it.
    over: Option<Over>,
    /// Each button held since it went down over a pickable, and which.
    pressed: Vec<(MouseButton, Entity)>,
}

/// A pickable under a pointer, and the hit that found it.
#[derive(Debug, Clone, Copy)]
struct Over {
    pickable: Entity,
    hit: RayHit3D,
}

impl Default for Pointer3D {
    fn default() -> Self {
        Self {
            filter: QueryFilter::new(),
            reach: Self::DEFAULT_REACH,
            pointers: Vec::new(),
            warned: HashSet::new(),
        }
    }
}

impl Pointer3D {
    /// How far a pointer's ray reaches by default, in metres.
    pub const DEFAULT_REACH: f32 = 1000.0;

    /// Every pointer over a pickable, and that pickable: the mouse while
    /// it hovers one, each finger while it is down on one.
    pub fn hovered(&self) -> impl Iterator<Item = (PointerId, Entity)> + '_ {
        self.pointers
            .iter()
            .filter_map(|tracked| Some((tracked.pointer, tracked.over?.pickable)))
    }

    /// The pickable `pointer` is over, if any.
    pub fn hovered_by(&self, pointer: PointerId) -> Option<Entity> {
        self.hovered()
            .find(|(by, _)| *by == pointer)
            .map(|(_, entity)| entity)
    }

    /// Whether any pointer is over `entity`.
    pub fn is_hovered(&self, entity: Entity) -> bool {
        self.hovered().any(|(_, over)| over == entity)
    }

    /// Which colliders the rays may meet.
    pub fn filter(&self) -> QueryFilter {
        self.filter
    }

    /// Lets the rays meet only what `filter` admits, from the next frame:
    /// a mask to click through glass on a layer of its own, sensors to
    /// click a trigger volume.
    pub fn set_filter(&mut self, filter: QueryFilter) {
        self.filter = filter;
    }

    /// How far the rays reach, in metres.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Lets the rays reach `metres`, from the next frame. One that is not
    /// above zero meets nothing.
    pub fn set_reach(&mut self, metres: f32) {
        self.reach = metres;
    }

    /// Forgets every pointer with no event: the simulation is off, and
    /// nothing is hovered or held over it.
    pub(crate) fn reset(&mut self) {
        self.pointers.clear();
    }

    /// One frame: each of `samples`' rays cast, and what changed for each
    /// pointer pushed to `out` — exits first, a pointer gone since last
    /// frame (or not sampled) exits what it was over.
    pub(crate) fn update(
        &mut self,
        world: &World,
        physics: &PhysicsWorld3D,
        samples: &[Sample],
        out: &mut Vec<PointerEvent3D>,
    ) {
        self.warn_unpickable(world);
        // What was despawned or unmarked is left first, named once more.
        for tracked in &mut self.pointers {
            if let Some(over) = tracked
                .over
                .filter(|over| !is_pickable(world, over.pickable))
            {
                out.push(event(tracked.pointer, PointerEventKind::Exit, over.hit));
                tracked.over = None;
            }
            tracked
                .pressed
                .retain(|(_, entity)| is_pickable(world, *entity));
        }
        // A pointer that is gone leaves what it was over.
        self.pointers.retain(|tracked| {
            let here = samples.iter().any(|s| s.pointer == tracked.pointer);
            if let (false, Some(over)) = (here, tracked.over) {
                out.push(event(tracked.pointer, PointerEventKind::Exit, over.hit));
            }
            here
        });
        for sample in samples {
            let hit = sample.ray.and_then(|ray| {
                query3d::ray(
                    world,
                    physics,
                    ray.origin,
                    ray.direction,
                    self.reach,
                    self.filter,
                )
            });
            let over = hit.and_then(|hit| over_of(world, hit));
            let index = match self
                .pointers
                .iter()
                .position(|t| t.pointer == sample.pointer)
            {
                Some(index) => index,
                None => {
                    self.pointers.push(Tracked {
                        pointer: sample.pointer,
                        over: None,
                        pressed: Vec::new(),
                    });
                    self.pointers.len() - 1
                }
            };
            let tracked = &mut self.pointers[index];
            tracked.step(sample, over, out);
            if sample.lifted {
                if let Some(over) = tracked.over {
                    out.push(event(sample.pointer, PointerEventKind::Exit, over.hit));
                }
                self.pointers.swap_remove(index);
            }
        }
    }

    /// Says once, for each [`Pickable`] on an entity with no 3D collider
    /// and no 3D body, that it picks nothing.
    fn warn_unpickable(&mut self, world: &World) {
        self.warned.retain(|&entity| world.is_alive(entity));
        for (entity, _) in world.query::<Pickable>() {
            if can_be_picked(world, entity) || !self.warned.insert(entity) {
                continue;
            }
            let name = world
                .get::<Name>(entity)
                .map_or_else(|| format!("{entity:?}"), |name| name.as_str().to_owned());
            let three_d = world.get::<Transform3D>(entity).is_some()
                || world.get::<Camera3D>(entity).is_some();
            if three_d {
                log::warn!(
                    "{name} is Pickable but has no 3D collider or body: no pointer can meet it"
                );
            } else {
                log::warn!("{name} is Pickable with no 3D collider: 2D picking is not built");
            }
        }
    }
}

impl Tracked {
    /// The pointer's ray met `over` this frame: its enter and exit, then
    /// its presses and releases.
    fn step(&mut self, sample: &Sample, over: Option<Over>, out: &mut Vec<PointerEvent3D>) {
        let pointer = self.pointer;
        let before = self.over.map(|o| o.pickable);
        let now = over.map(|o| o.pickable);
        if before != now {
            if let Some(old) = self.over {
                out.push(event(pointer, PointerEventKind::Exit, old.hit));
            }
            if let Some(new) = over {
                out.push(event(pointer, PointerEventKind::Enter, new.hit));
            }
        }
        self.over = over;
        for &button in &sample.pressed {
            self.pressed.retain(|(held, _)| *held != button);
            if let Some(over) = over {
                out.push(event(pointer, PointerEventKind::Press(button), over.hit));
                self.pressed.push((button, over.pickable));
            }
        }
        for &button in &sample.released {
            let went_down_on = self
                .pressed
                .iter()
                .position(|(held, _)| *held == button)
                .map(|at| self.pressed.swap_remove(at).1);
            if let Some(over) = over {
                out.push(event(pointer, PointerEventKind::Release(button), over.hit));
                if went_down_on == Some(over.pickable) {
                    out.push(event(pointer, PointerEventKind::Click(button), over.hit));
                }
            }
        }
    }
}

/// The pickable a hit names — the collider when it is marked, else its
/// body when that is — or `None`: the hit still hid what is behind it.
fn over_of(world: &World, hit: RayHit3D) -> Option<Over> {
    let pickable = [hit.entity, hit.body]
        .into_iter()
        .find(|&entity| world.get::<Pickable>(entity).is_some())?;
    Some(Over { pickable, hit })
}

/// Whether `entity` is alive and still marked.
fn is_pickable(world: &World, entity: Entity) -> bool {
    world.is_alive(entity) && world.get::<Pickable>(entity).is_some()
}

/// Whether a ray can name `entity`: it has a 3D collider, or it is a 3D
/// body, which its compound's colliders name.
fn can_be_picked(world: &World, entity: Entity) -> bool {
    world.get::<Collider3D>(entity).is_some()
        || fanalor_physics3d::colliders::owner::of(world, entity) == Some(entity)
}

/// The event `kind` of `pointer` at `hit`.
fn event(pointer: PointerId, kind: PointerEventKind, hit: RayHit3D) -> PointerEvent3D {
    PointerEvent3D {
        pointer,
        kind,
        entity: hit.entity,
        body: hit.body,
        point: hit.point,
        normal: hit.normal,
        distance: hit.distance,
    }
}
