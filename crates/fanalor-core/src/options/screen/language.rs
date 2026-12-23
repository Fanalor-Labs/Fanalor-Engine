//! The language row: the languages the game's tables are there for, each
//! in its own words, and the row hidden when there is nothing to choose.

use fanalor_ecs::Entity;
use fanalor_scene::{Locale, UiHidden};

use crate::app::Tick;
use crate::prefab_parts::Parts;

/// The part the row is found by.
const PART: &str = "Language";

/// The row, if the prefab has one, and what it offers: each language as
/// its table is named (`es`) and as it names itself (`Español`), sorted by
/// the first — the current language among them even with no table of its
/// own, so the row can show where it starts. With fewer than two there is
/// nothing to choose: the row is hidden, and a prefab without one is no
/// warning (a game copied from 0.6.1's prefab, or not translated).
pub(super) fn row(tick: &mut Tick<'_>, parts: &Parts) -> (Option<Entity>, Vec<(String, String)>) {
    let languages = offered(tick.locale);
    let row = if languages.len() < 2 {
        parts.find(PART)
    } else {
        parts.get(PART)
    };
    if let Some(row) = row.filter(|_| languages.len() < 2) {
        tick.world.insert(row, UiHidden);
    }
    (row, languages)
}

/// The languages to offer, named.
fn offered(locale: &Locale) -> Vec<(String, String)> {
    let mut languages = locale.languages();
    let now = locale.language();
    if !now.is_empty() && !languages.iter().any(|l| l == now) {
        languages.push(now.to_owned());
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
