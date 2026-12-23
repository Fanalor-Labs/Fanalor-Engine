//! The languages a game is translated into: one per table under
//! `locale/`, each named in its own words.

use super::{table_path, Locale, StringTable, LOCALE_DIR};

/// The key a table names its own language under, in that language:
/// `"language.name": "Español"` — what a list of languages shows for it.
pub const LANGUAGE_NAME_KEY: &str = "language.name";

impl Locale {
    /// The languages a table is there for, sorted — `en`, `es`, `pt-BR` —
    /// from the disk or the web build's pack alike. None with no
    /// `locale/` folder, or no asset root; a file whose name is not a
    /// language name (`notes.txt`) is not one.
    pub fn languages(&self) -> Vec<String> {
        let Some(root) = &self.root else {
            return Vec::new();
        };
        let dir = root.join(LOCALE_DIR);
        let files = match fanalor_assets::fs::files_in(&dir) {
            Ok(files) => files,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(e) => {
                log::warn!("cannot list the languages in {}: {e}", dir.display());
                return Vec::new();
            }
        };
        files
            .iter()
            .filter_map(|file| file.strip_suffix(".ron"))
            .filter(|language| table_path(language).is_some())
            .map(str::to_owned)
            .collect()
    }

    /// What `language` calls itself: its table's
    /// [`LANGUAGE_NAME_KEY`](LANGUAGE_NAME_KEY) string, else the
    /// language's own name (`es`) — a table that does not name its
    /// language, or will not read, is listed by its file name. The current
    /// language's is read from the strings already loaded; another's table
    /// is read for it each call, not kept: a list of languages is made when
    /// a menu opens, the tables are small, and a table saved since shows
    /// its new name the next time.
    pub fn name_of(&self, language: &str) -> String {
        if language == self.language {
            if let Some(name) = self.strings.get(LANGUAGE_NAME_KEY) {
                return name.clone();
            }
            return language.to_owned();
        }
        let (Some(root), Some(path)) = (&self.root, table_path(language)) else {
            return language.to_owned();
        };
        match StringTable::load(&root.join(path.as_str())) {
            Ok(mut table) => table
                .strings
                .remove(LANGUAGE_NAME_KEY)
                .unwrap_or_else(|| language.to_owned()),
            Err(e) => {
                log::debug!("{language}'s table does not name it: {e}");
                language.to_owned()
            }
        }
    }
}
