//! The HUD's gem count: the screen-space text named [`GEMS`] — this run's
//! own player's gems, and how many still lie about.
//!
//! Drawn on every end from what that end's world holds: the gems are sent
//! to every client wherever they are (`always_relevant`), so the count
//! left is the match's; another player's count may be out of interest, so
//! only this run's own is shown.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{Name, Text};

use crate::{Gem, Player};

/// The HUD text the count is written into.
pub const GEMS: &str = "Gems";

/// The line the count reads: this player's gems, and those left.
pub fn line(mine: u32, left: u32) -> String {
    format!("Gems {mine} ({left} left)")
}

/// Writes `player`'s gems — none before it is spawned — and the gems still
/// lying about into the [`GEMS`] text, if the scene has one; unchanged
/// text is not touched.
pub fn draw(world: &mut World, player: Option<Entity>) {
    let mine = player
        .and_then(|player| world.get::<Player>(player))
        .map_or(0, |p| p.gems);
    let left = world.query::<Gem>().count() as u32;
    let line = line(mine, left);
    let text = world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == GEMS)
        .map(|(entity, _)| entity);
    if let Some(text) = text.and_then(|entity| world.get_mut::<Text>(entity)) {
        if text.content != line {
            text.content = line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_this_player_s_and_those_left() {
        let mut world = World::new();
        let text = world.spawn();
        world.insert(text, Name::new(GEMS));
        world.insert(text, Text::default());
        let player = world.spawn();
        world.insert(
            player,
            Player {
                gems: 1,
                ..Player::default()
            },
        );
        let other = world.spawn();
        world.insert(
            other,
            Player {
                gems: 5,
                ..Player::default()
            },
        );
        for _ in 0..3 {
            let gem = world.spawn();
            world.insert(gem, Gem::default());
        }
        draw(&mut world, Some(player));
        assert_eq!(
            world.get::<Text>(text).expect("kept").content,
            "Gems 1 (3 left)"
        );
        draw(&mut world, None);
        assert_eq!(
            world.get::<Text>(text).expect("kept").content,
            "Gems 0 (3 left)"
        );
    }
}
