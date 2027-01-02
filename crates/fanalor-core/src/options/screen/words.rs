//! The prefab's own words — its title, tab names, buttons and tooltips —
//! in the current language: each part the shipped prefab has is looked up
//! by a key of the engine's (`options.title`, `options.tip.back`), and
//! what the prefab says is the fallback. An untranslated game looks as
//! authored, a restyled copy keeps its own words where its table has none,
//! and a text or tooltip that names a `key` of its own is the locale's
//! (`Locale::localize` writes it) and left alone.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{Locale, Text, UiTooltip};

use crate::prefab_parts::Parts;

/// The shipped prefab's texts the code writes nothing else into: the part,
/// and its key.
const TEXTS: [(&str, &str); 6] = [
    ("Options title", "options.title"),
    ("Display tab label", "options.tab.display"),
    ("Audio tab label", "options.tab.audio"),
    ("Controls tab label", "options.tab.controls"),
    ("Reset controls label", "options.reset_controls"),
    ("Back label", "options.back"),
];

/// The shipped prefab's tooltips: the part, and its key.
const TIPS: [(&str, &str); 6] = [
    ("Display mode", "options.tip.display_mode"),
    ("Resolution", "options.tip.resolution"),
    ("VSync", "options.tip.vsync"),
    ("HUD size", "options.tip.hud_size"),
    ("Reset controls", "options.tip.reset_controls"),
    ("Back", "options.tip.back"),
];

/// The key of every volume row's tooltip, copied from the template.
pub(super) const VOLUME_TIP: &str = "options.tip.volume";
/// The key of every binding row's tooltip.
pub(super) const BINDING_TIP: &str = "options.tip.binding";
/// The key of the graphics quality row's tooltip.
pub(super) const QUALITY_TIP: &str = "options.tip.quality";
/// The key of the language row's tooltip.
pub(super) const LANGUAGE_TIP: &str = "options.tip.language";

/// One of the prefab's words: where it is, its key, and what the prefab
/// says.
#[derive(Debug)]
pub(super) struct Word {
    entity: Entity,
    /// The tooltip's text rather than the text's content.
    tooltip: bool,
    key: &'static str,
    authored: String,
}

/// The words of the parts `parts` finds — none warned about: a part a
/// restyled prefab dropped has no words to translate — and the tooltips
/// of `rows`, each with its key.
pub(super) fn gather(world: &World, parts: &Parts, rows: &[(Entity, &'static str)]) -> Vec<Word> {
    let mut words = Vec::new();
    for (part, key) in TEXTS {
        let Some(entity) = parts.find(part) else {
            continue;
        };
        if let Some(text) = world.get::<Text>(entity).filter(|t| t.key.is_none()) {
            words.push(Word {
                entity,
                tooltip: false,
                key,
                authored: text.content.clone(),
            });
        }
    }
    let tips = TIPS
        .iter()
        .filter_map(|&(part, key)| Some((parts.find(part)?, key)))
        .chain(rows.iter().copied());
    for (entity, key) in tips {
        if let Some(tip) = world.get::<UiTooltip>(entity).filter(|t| t.key.is_none()) {
            words.push(Word {
                entity,
                tooltip: true,
                key,
                authored: tip.text.clone(),
            });
        }
    }
    words
}

/// Writes every word in `locale`'s language: on open, and when the
/// language changes. A part despawned since is skipped.
pub(super) fn show(world: &mut World, locale: &Locale, words: &[Word]) {
    for word in words {
        let said = locale.text_or(word.key, &word.authored);
        if word.tooltip {
            if let Some(tip) = world.get_mut::<UiTooltip>(word.entity) {
                if tip.text != said {
                    tip.text = said.to_owned();
                }
            }
        } else if let Some(text) = world.get_mut::<Text>(word.entity) {
            if text.content != said {
                text.content = said.to_owned();
            }
        }
    }
}
