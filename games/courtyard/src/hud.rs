//! The HUD's gem count: the screen-space text named [`GEMS`].

use fanalor_ecs::World;
use fanalor_scene::{Name, Text};

use crate::{Gem, Player};

/// The HUD text the count is written into.
pub const GEMS: &str = "Gems";

/// The line the count reads: gems taken out of all there were.
pub fn line(taken: u32, left: u32) -> String {
    format!("Gems {taken} / {}", taken + left)
}

/// Writes the players' gems and the gems still lying about into the
/// [`GEMS`] text, if the scene has one; unchanged text is not touched.
pub fn draw(world: &mut World) {
    let taken = world.query::<Player>().map(|(_, p)| p.gems).sum::<u32>();
    let left = world.query::<Gem>().count() as u32;
    let line = line(taken, left);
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
    fn the_count_is_taken_out_of_all() {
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
        for _ in 0..3 {
            let gem = world.spawn();
            world.insert(gem, Gem::default());
        }
        draw(&mut world);
        assert_eq!(world.get::<Text>(text).expect("kept").content, "Gems 1 / 4");
    }
}
