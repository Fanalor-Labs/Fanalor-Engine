//! The language row: the languages a player can choose, each in its own
//! words, and the row hidden when there is nothing to choose.

use fanalor_ecs::Entity;
use fanalor_scene::{Locale, UiDropdown, UiHidden};

use crate::app::Tick;
use crate::prefab_parts::Parts;

/// The part the row is found by.
const PART: &str = "Language";

/// The row, if the prefab has one, and what it offers: each language as
/// its table is named (`es`) and as it names itself (`Español`), sorted by
/// the first.
///
/// The row is optional and never warned about: a game's copy of a prefab
/// from before 0.6.2 has none, and a game that does not want one deletes
/// it. A part called `Language` that is not a dropdown is the game's own
/// (a label of its own, from before there was a row): it is left as it is,
/// said at debug, and there is no row. With fewer than two languages there
/// is nothing to choose, and the row is hidden.
pub(super) fn row(tick: &mut Tick<'_>, parts: &Parts) -> (Option<Entity>, Vec<(String, String)>) {
    let languages = offered(tick.locale);
    let row = parts.find(PART).filter(|&entity| {
        let dropdown = tick.world.get::<UiDropdown>(entity).is_some();
        if !dropdown {
            log::debug!("the options prefab's {PART:?} is no dropdown: the game's, left as it is");
        }
        dropdown
    });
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
