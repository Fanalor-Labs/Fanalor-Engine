//! The parts of a screen spawned from a prefab, found by their names: what
//! the options and lobby screens fill in, so a game restyles either by
//! editing its file and keeping the names.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use fanalor_ecs::{Entity, World};
use fanalor_scene::Name;

/// The parts already said to be missing, by screen: once a run is news, every
/// time the screen opens is noise — a game that left a part out on purpose
/// opens its menu many times.
static SAID: Mutex<Option<HashSet<(&'static str, String)>>> = Mutex::new(None);

/// Every entity of a spawned screen by name; the first of a name wins.
pub(crate) struct Parts {
    named: HashMap<String, Entity>,
    /// What the screen is called in a warning: "the options prefab".
    screen: &'static str,
}

impl Parts {
    /// The named entities among `entities`, of the screen called `screen`.
    pub(crate) fn of(world: &World, entities: &[Entity], screen: &'static str) -> Self {
        let mut named = HashMap::new();
        for &entity in entities {
            if let Some(name) = world.get::<Name>(entity) {
                named.entry(name.as_str().to_owned()).or_insert(entity);
            }
        }
        Self { named, screen }
    }

    /// The part called `name`, or `None` with a warning — the first time
    /// this run the screen lacks it: a prefab restyled without one loses
    /// that row, not the screen.
    pub(crate) fn get(&self, name: &str) -> Option<Entity> {
        let found = self.find(name);
        if found.is_none() && first_time(self.screen, name) {
            log::warn!(
                "the {} prefab has no part named {name:?}; that row is left out",
                self.screen
            );
        }
        found
    }

    /// The part called `name`, or `None`, said nowhere: a part a screen
    /// does without.
    pub(crate) fn find(&self, name: &str) -> Option<Entity> {
        self.named.get(name).copied()
    }
}

/// Whether the part `name` of `screen` is said missing for the first time
/// this run.
fn first_time(screen: &'static str, name: &str) -> bool {
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    said.get_or_insert_with(HashSet::new)
        .insert((screen, name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_missing_at_every_open_is_warned_about_once() {
        crate::logging::init(false);
        let mut capture = crate::logging::capture();
        let world = World::new();
        for _ in 0..3 {
            let parts = Parts::of(&world, &[], "warned-once");
            assert_eq!(parts.get("VSync label"), None);
        }
        let said = capture
            .drain()
            .into_iter()
            .filter(|line| line.message.contains("the warned-once prefab has no part"))
            .count();
        assert_eq!(said, 1, "three opens, one warning");
    }

    #[test]
    fn a_missing_part_is_said_once_a_run() {
        let mut world = World::new();
        let row = world.spawn();
        world.insert(row, Name::new("Row"));
        let parts = Parts::of(&world, &[row], "said-once test");
        assert_eq!(parts.get("Row"), Some(row));
        assert!(first_time("said-once test", "Other"), "not said yet");
        assert!(!first_time("said-once test", "Other"), "then said");
        assert_eq!(parts.get("Gone"), None);
        assert!(
            !first_time("said-once test", "Gone"),
            "get said it the first time"
        );
        assert!(first_time("another screen", "Gone"), "by screen");
        assert_eq!(parts.find("Quiet"), None);
        assert!(first_time("said-once test", "Quiet"), "find says nothing");
    }
}
