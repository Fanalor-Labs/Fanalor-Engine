//! Stage 183's acceptance: a folder of prefabs drawn one a frame and read
//! back from disk in one; the dependency walk through a nested prefab to
//! a model's image, and exactly the thumbnails holding it drawn again; a
//! sine's waveform; a corrupt kept picture drawn again and said once (the
//! limit is `cache/tests.rs`'s). The GPU ones skip without an adapter
//! unless `FANALOR_REQUIRE_GPU=1`.

mod folder;
mod helpers;
mod pictures;
mod recovered;
mod walked;
