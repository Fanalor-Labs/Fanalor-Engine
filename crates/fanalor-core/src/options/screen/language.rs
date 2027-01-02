//! The language row: the languages a player can choose, each in its own
//! words, and the row hidden when there is nothing to choose.

use fanalor_ecs::Entity;
use fanalor_scene::{Locale, UiHidden};

use super::rows;
use crate::app::Tick;
use crate::prefab_parts::Parts;

/// The part the row is found by.
const PART: &str = "Language";

/// The row, if the prefab has one, and what it offers: each language as
/// its table is named (`es`) and as it names itself (`Español`), sorted by
/// the first.
///
/// The row is optional ([`rows::optional_dropdown`]): a game's copy of a
/// prefab from before 0.6.2 has none. With fewer than two languages there is
/// nothing to choose, and the row is hidden.
pub(super) fn row(tick: &mut Tick<'_>, parts: &Parts) -> (Option<Entity>, Vec<(String, String)>) {
    let languages = offered(tick.locale);
    let row = rows::optional_dropdown(tick.world, parts, PART);
    if let Some(row) = row.filter(|_| languages.len() < 2) {
        tick.world.insert(row, UiHidden);
    }
    (row, languages)
}

/// The languages a player can choose: those with a table, and the one the
/// game starts in even without one — a game written in English and
/// translated into Spanish offers both, the first by its code (`en`)
/// unless a table names it. A language the game switched to with no table
/// is not offered: choosing it back would show keys.
fn offered(locale: &Locale) -> Vec<(String, String)> {
    let mut languages = locale.languages();
    let starting = locale.starting_language();
    if !starting.is_empty() && !languages.iter().any(|l| l == starting) {
        languages.push(starting.to_owned());
        languages.sort();
    }
    languages
        .into_iter()
        .map(|language| {
            let name = locale.name_of(&language);
            (language, name)
        })
        .collect()
}
