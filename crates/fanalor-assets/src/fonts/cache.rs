//! Layouts kept between frames: shaping every text twice a frame (once to
//! rasterize, once to draw) would be most of a frame's text cost.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use super::layout::{TextLayout, Wrap};
use super::span::Span;

/// How many layouts one generation holds before it ages. Far more than a
/// screen of text; a game that lays out a new string every frame (a timer)
/// churns through it without growing.
const CAPACITY: usize = 4096;

/// What one layout was made from, and the layout.
#[derive(Debug)]
struct Entry {
    text: String,
    spans: Vec<Span>,
    wrap: Wrap,
    /// `None` is cached too: a text whose fonts have no face.
    layout: Option<Arc<TextLayout>>,
}

/// The layouts kept, in two generations: those used since the last ageing,
/// and those that were used before it. A full `young` becomes `old`, whose
/// unused are dropped; one used again is young again. So a text drawn every
/// frame outlives any number of strings laid out once — measured at a width
/// tried and dropped — short of [`CAPACITY`] of them in one frame.
#[derive(Debug, Default)]
struct Generations {
    young: HashMap<u64, Entry>,
    old: HashMap<u64, Entry>,
}

impl Generations {
    /// The entry under `key` if `is` says it is the one, young from now on.
    fn find(&mut self, key: u64, is: impl Fn(&Entry) -> bool) -> Option<Option<Arc<TextLayout>>> {
        if let Some(entry) = self.young.get(&key).filter(|entry| is(entry)) {
            return Some(entry.layout.clone());
        }
        let entry = self.old.remove(&key).filter(|entry| is(entry))?;
        let layout = entry.layout.clone();
        self.keep(key, entry);
        Some(layout)
    }

    fn keep(&mut self, key: u64, entry: Entry) {
        if self.young.len() >= CAPACITY {
            self.old = std::mem::take(&mut self.young);
        }
        self.young.insert(key, entry);
    }

    fn clear(&mut self) {
        self.young.clear();
        self.old.clear();
    }
}

/// Layouts by what they were made from. Behind a mutex so that a layout
/// can be asked for through `&Fonts`, which the draw holds.
#[derive(Debug, Default)]
pub(crate) struct LayoutCache {
    entries: Mutex<Generations>,
}

impl LayoutCache {
    /// The layout of `text` in `spans` at `wrap`, made by `make` the first
    /// time.
    pub fn get_or(
        &self,
        text: &str,
        spans: &[Span],
        wrap: Wrap,
        make: impl FnOnce() -> Option<TextLayout>,
    ) -> Option<Arc<TextLayout>> {
        let key = key(text, spans, wrap);
        let is = |entry: &Entry| entry.text == text && entry.spans == spans && entry.wrap == wrap;
        if let Ok(mut entries) = self.entries.lock() {
            if let Some(layout) = entries.find(key, is) {
                return layout;
            }
        }
        let layout = make().map(Arc::new);
        if let Ok(mut entries) = self.entries.lock() {
            entries.keep(
                key,
                Entry {
                    text: text.to_owned(),
                    spans: spans.to_vec(),
                    wrap,
                    layout: layout.clone(),
                },
            );
        }
        layout
    }

    /// Forgets every layout: a font was reloaded or the fallback chain
    /// changed, so glyph ids and advances may differ.
    pub fn clear(&mut self) {
        match self.entries.get_mut() {
            Ok(entries) => entries.clear(),
            // A panic while the lock was held left it poisoned; the map is
            // still a map, and emptying it is always safe.
            Err(poisoned) => poisoned.into_inner().clear(),
        }
    }

    /// How many layouts are kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .map_or(0, |entries| entries.young.len() + entries.old.len())
    }
}

fn key(text: &str, spans: &[Span], wrap: Wrap) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    spans.hash(&mut hasher);
    wrap.hash(&mut hasher);
    hasher.finish()
}
