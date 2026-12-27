//! Layouts kept between frames: shaping every text twice a frame (once to
//! rasterize, once to draw) would be most of a frame's text cost.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use super::layout::{TextLayout, Wrap};
use super::span::Span;

/// How many layouts are kept. Far more than a screen of text; a game that
/// lays out a new string every frame (a timer) churns through it without
/// growing.
const CAPACITY: usize = 4096;

/// How many layouts are made before the cache's clock moves on, and how
/// many places a full cache makes at once: small enough to tell what a
/// frame uses from what was used a while ago, large enough that making room
/// is rare.
const AGE: usize = 512;

/// What one layout was made from, and the layout.
#[derive(Debug)]
struct Entry {
    text: String,
    spans: Vec<Span>,
    wrap: Wrap,
    /// `None` is cached too: a text whose fonts have no face.
    layout: Option<Arc<TextLayout>>,
    /// The cache's clock when it was last asked for.
    used: u64,
}

/// The layouts kept, each with when it was last used, on a clock that
/// counts [`AGE`] layouts made. A full cache drops those unused the longest,
/// so a text drawn every frame outlives any number of strings laid out once
/// — measured at a width tried and dropped.
#[derive(Debug, Default)]
struct Kept {
    entries: HashMap<u64, Entry>,
    clock: u64,
    /// Layouts made since the clock last moved.
    made: usize,
}

impl Kept {
    /// The layout under `key` if `is` says it is the one, used now.
    fn find(&mut self, key: u64, is: impl Fn(&Entry) -> bool) -> Option<Option<Arc<TextLayout>>> {
        let entry = self.entries.get_mut(&key).filter(|entry| is(entry))?;
        entry.used = self.clock;
        Some(entry.layout.clone())
    }

    fn keep(&mut self, key: u64, mut entry: Entry) {
        if self.entries.len() >= CAPACITY {
            self.make_room();
        }
        if self.made >= AGE {
            self.made = 0;
            self.clock += 1;
        }
        self.made += 1;
        entry.used = self.clock;
        self.entries.insert(key, entry);
    }

    /// Drops the longest unused until [`AGE`] places are free.
    fn make_room(&mut self) {
        while self.entries.len() > CAPACITY - AGE {
            let Some(oldest) = self.entries.values().map(|entry| entry.used).min() else {
                return;
            };
            self.entries.retain(|_, entry| entry.used > oldest);
        }
    }
}

/// Layouts by what they were made from. Behind a mutex so that a layout
/// can be asked for through `&Fonts`, which the draw holds.
#[derive(Debug, Default)]
pub(crate) struct LayoutCache {
    entries: Mutex<Kept>,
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
        if let Ok(mut kept) = self.entries.lock() {
            if let Some(layout) = kept.find(key, is) {
                return layout;
            }
        }
        let layout = make().map(Arc::new);
        if let Ok(mut kept) = self.entries.lock() {
            kept.keep(
                key,
                Entry {
                    text: text.to_owned(),
                    spans: spans.to_vec(),
                    wrap,
                    layout: layout.clone(),
                    used: 0,
                },
            );
        }
        layout
    }

    /// Forgets every layout: a font was reloaded or the fallback chain
    /// changed, so glyph ids and advances may differ.
    pub fn clear(&mut self) {
        match self.entries.get_mut() {
            Ok(kept) => kept.entries.clear(),
            // A panic while the lock was held left it poisoned; the map is
            // still a map, and emptying it is always safe.
            Err(poisoned) => poisoned.into_inner().entries.clear(),
        }
    }

    /// How many layouts are kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.lock().map_or(0, |kept| kept.entries.len())
    }
}

fn key(text: &str, spans: &[Span], wrap: Wrap) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    spans.hash(&mut hasher);
    wrap.hash(&mut hasher);
    hasher.finish()
}
