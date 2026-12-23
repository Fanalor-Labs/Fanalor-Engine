//! The language a game is in, and its strings: one table per language,
//! `locale/<language>.ron`, keys to strings.

mod fill;
mod languages;
mod table;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use fanalor_assets::{AssetPath, Fonts};
use fanalor_ecs::World;

pub use fill::fill;
pub use languages::LANGUAGE_NAME_KEY;
pub use table::{StringTable, TableError};

use crate::Text;

/// The folder under the asset root the string tables are in.
pub const LOCALE_DIR: &str = "locale";

/// The current language and its string table.
///
/// Godot's `TranslationServer` with one CSV column per file, Unity's
/// string tables: a [`Text`] naming a [`key`](Text::key) shows the current
/// table's string for it, and a game asks for strings it builds itself with
/// [`text`](Self::text). A key the table lacks — or a language with no table
/// at all — shows the key itself, logged once per key and language: a
/// missing translation shows where it is missing rather than as nothing.
///
/// Tables are read through the asset funnel, so a web build reads them from
/// its bundle, and a saved table is read again while the game runs.
#[derive(Debug, Default)]
pub struct Locale {
    root: Option<PathBuf>,
    language: String,
    strings: HashMap<String, String>,
    /// The current table's fallback fonts.
    fonts: Vec<AssetPath>,
    /// Keys already warned about in this language.
    missing: RefCell<HashSet<String>>,
    /// Keys [`text_or`](Self::text_or) already fell back for in this
    /// language: said once, at debug.
    defaulted: RefCell<HashSet<String>>,
    /// Whether the game chose the language ([`Self::set_language`]) rather
    /// than starting in it: a chosen language with no table is a failure.
    chosen: bool,
    /// The language the locale was opened in: switching back to it is no
    /// more a failure than starting in it was.
    starting: String,
}

impl Locale {
    /// A locale reading its tables under `root`, in `language`.
    pub fn open(root: impl Into<PathBuf>, language: &str) -> Self {
        let mut locale = Self {
            root: Some(root.into()),
            starting: language.to_owned(),
            ..Self::default()
        };
        locale.switch(language, false);
        locale
    }

    /// The current language, as its table is named: `en`, `es`, `pt-BR`.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The language the game started in, as [`open`](Self::open) was given
    /// it: what a list of languages offers even with no table of its own
    /// (a game written in English, translated into Spanish).
    pub fn starting_language(&self) -> &str {
        &self.starting
    }

    /// Switches to `language` and reads its table. A language with no table
    /// is still switched to — its texts show their keys — and said so;
    /// `false` then, or for a name no file can have. Back to the
    /// [starting language](Self::starting_language), a missing table is
    /// said as it was at the start.
    pub fn set_language(&mut self, language: &str) -> bool {
        let chosen = language != self.starting;
        self.switch(language, chosen)
    }

    fn switch(&mut self, language: &str, chosen: bool) -> bool {
        self.chosen = chosen;
        self.language = language.to_owned();
        self.strings.clear();
        self.fonts.clear();
        self.missing.borrow_mut().clear();
        self.defaulted.borrow_mut().clear();
        self.read()
    }

    /// Reads the current language's table again if `path` is it; whether it
    /// was. A table that no longer reads keeps the strings already read.
    pub fn reload(&mut self, path: &AssetPath) -> bool {
        if table_path(&self.language).as_ref() != Some(path) {
            return false;
        }
        self.missing.borrow_mut().clear();
        self.defaulted.borrow_mut().clear();
        self.read();
        true
    }

    fn read(&mut self) -> bool {
        let Some(path) = table_path(&self.language) else {
            log::warn!(
                "{:?} is not a language a table can be named for",
                self.language
            );
            return false;
        };
        let Some(root) = &self.root else {
            return false;
        };
        match StringTable::load(&root.join(path.as_str())) {
            Ok(table) => {
                log::info!(
                    "strings for {} ({} keys)",
                    self.language,
                    table.strings.len()
                );
                self.strings = table.strings;
                self.fonts = table
                    .fonts
                    .iter()
                    .filter_map(|raw| match AssetPath::new(raw) {
                        Ok(path) => Some(path),
                        Err(e) => {
                            log::warn!("{} names the font {raw:?}: {e}", self.language);
                            None
                        }
                    })
                    .collect();
                true
            }
            Err(TableError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                // On the disk only: a web build's pack has no folders to
                // ask, and its starting language is said, not warned.
                let has_tables = root.join(LOCALE_DIR).is_dir();
                if missing_table_is_a_failure(self.chosen, has_tables) {
                    log::warn!(
                        "no strings for {} (no {}); texts show their keys",
                        self.language,
                        path.as_str()
                    );
                } else {
                    log::info!(
                        "no strings for {} (no {}); texts show their keys",
                        self.language,
                        path.as_str()
                    );
                }
                false
            }
            Err(error) => {
                log::warn!(
                    "no strings for {}: {error}; texts show their keys",
                    self.language
                );
                false
            }
        }
    }

    /// The current language's string for `key`, or the key itself when the
    /// table lacks it — logged the first time.
    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(string) = self.strings.get(key) {
            return string;
        }
        if first_miss(&self.missing, key) {
            log::warn!("no {:?} string for the key {key:?}", self.language);
        }
        key
    }

    /// The current language's string for `key`, or `fallback` when the
    /// table lacks it — for a text that has words of its own to show
    /// untranslated, as the engine's do (the options screen's, in
    /// English). Unlike [`text`](Self::text) a missing key is no warning:
    /// a game need not translate the engine's every word, and one that
    /// does not is in English rather than wrong. Said once per key and
    /// language at debug, for a translator looking for what is left.
    pub fn text_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        if let Some(string) = self.strings.get(key) {
            return string;
        }
        if first_miss(&self.defaulted, key) {
            log::debug!(
                "no {:?} string for the key {key:?}; it shows {fallback:?}",
                self.language
            );
        }
        fallback
    }

    /// The fonts the current language's table names, tried after a text's
    /// own font for the glyphs it lacks.
    pub fn fonts(&self) -> &[AssetPath] {
        &self.fonts
    }

    /// Makes the current language's [`fonts`](Self::fonts) the fallback
    /// chain of `fonts`. Every frame, after [`localize`](Self::localize):
    /// unchanged, it costs a comparison.
    pub fn apply_fonts(&self, fonts: &mut Fonts) {
        fonts.set_fallbacks(&self.fonts);
    }

    /// Writes into every keyed [`Text`] its string in the current language.
    /// Every frame: a text spawned, a key edited, a language switched or a
    /// table reloaded is the next frame's content.
    pub fn localize(&self, world: &mut World) {
        for (_, text) in world.query_mut::<Text>() {
            let Some(key) = text.key.as_deref() else {
                continue;
            };
            let string = self.text(key);
            if text.content != string {
                text.content = string.to_owned();
            }
        }
        for (_, tooltip) in world.query_mut::<crate::UiTooltip>() {
            let Some(key) = tooltip.key.as_deref() else {
                continue;
            };
            let string = self.text(key);
            if tooltip.text != string {
                tooltip.text = string.to_owned();
            }
        }
    }
}

/// Whether `key` is missing for the first time in `said`, noted if so —
/// without a new string for a key already noted: a text whose key is
/// missing asks every frame.
fn first_miss(said: &RefCell<HashSet<String>>, key: &str) -> bool {
    let mut said = said.borrow_mut();
    !said.contains(key) && said.insert(key.to_owned())
}

/// Whether a language with no table is a failure, warned about, rather
/// than a game that is not translated, said: a language the game `chosen`
/// is one, and so is the language it starts in when it `has_tables` — a
/// `locale/` folder — for others. Only the starting language of a game
/// with no tables at all is no news: every sample, at every start (stage
/// 162 found it warned there).
fn missing_table_is_a_failure(chosen: bool, has_tables: bool) -> bool {
    chosen || has_tables
}

/// Where `language`'s table is, or `None` for a name that is no file name:
/// letters, digits, `-` and `_` only.
pub fn table_path(language: &str) -> Option<AssetPath> {
    let plain = !language.is_empty()
        && language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    plain
        .then(|| AssetPath::new(&format!("{LOCALE_DIR}/{language}.ron")).ok())
        .flatten()
}

#[cfg(test)]
mod tests;
