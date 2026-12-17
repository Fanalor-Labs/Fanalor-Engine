//! What the thumbnails have made so far, for a tool or a test.

/// How many thumbnails were made, and when: what a tool reads to see the
/// cache at work (the editor bridge's `thumbnails`), and a test.
///
/// Non-exhaustive, so a count can be added in a 0.6.x patch; read only,
/// made by the engine, never by a struct literal outside it:
///
/// ```compile_fail
/// let stats = fanalor_core::ThumbnailStats {
///     frames: 0,
///     drawn: 0,
///     read: 0,
///     most_drawn_in_a_frame: 0,
///     shown: 0,
///     first_asked: None,
///     last_shown: None,
/// };
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ThumbnailStats {
    /// Frames the thumbnails were updated in.
    pub frames: u64,
    /// Pictures drawn by their generator, in all.
    pub drawn: u64,
    /// Pictures read from the disk cache, in all.
    pub read: u64,
    /// The most drawn in one frame.
    pub most_drawn_in_a_frame: u64,
    /// Thumbnails with a picture now.
    pub shown: usize,
    /// The frame (counting from 0) a thumbnail was first asked for in.
    pub first_asked: Option<u64>,
    /// The last frame a picture arrived in, drawn or read.
    pub last_shown: Option<u64>,
}
