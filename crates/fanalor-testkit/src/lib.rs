//! Headless GPU scaffolding shared by every crate's integration tests, and
//! the few measurements and fixtures several crates' tests make the same
//! way — among them [`ClosedPort`], a loopback port that refuses
//! connections.
//!
//! Never shipped: `publish = false`, a dev-dependency of every crate but
//! `fanalor-bench`, whose GPU benchmarks make their device the same way.
//! Its code is test code, so it may print and unwrap as tests do
//! (docs/CONVENTIONS.md, "Logging and printing"). It exists because each
//! integration test is its own binary and each crate its own `tests/` tree, so
//! the alternative is the same adapter-acquisition and readback code copied
//! once per crate — which is what it was until three copies were due.
//!
//! It depends on `fanalor-render` for `wgpu`, like every other non-render
//! crate, and declares no `wgpu` of its own.

#![warn(missing_docs)]

#[cfg(not(target_arch = "wasm32"))]
mod closed_port;
mod device;
mod evidence;
pub mod gltf;
mod image_bytes;
mod pixel;
mod png_file;
mod readback;
mod rotation;
mod scratch;
pub mod synth;
mod workspace_assets;

#[cfg(not(target_arch = "wasm32"))]
pub use closed_port::ClosedPort;
pub use device::{headless_device, wait_idle};
pub use evidence::{adapter_line, artifacts_root, Evidence, Report, ARTIFACTS_VAR, REPORT_FILE};
pub use image_bytes::{jpeg_bytes, png_bytes, png_bytes_with, ring_png};
pub use pixel::{Rgba, CLEAR};
pub use png_file::{write_png, write_png_rgba};
pub use readback::{read_buffer, read_texture};
pub use rotation::rotation_apart;
pub use scratch::{scratch_root, Scratch, KEEP_SCRATCH_VAR};
pub use workspace_assets::{
    copy_bundled_font, copy_workspace_asset, BUNDLED_FONT, NOTO_ARABIC, NOTO_DEVANAGARI,
    NOTO_HEBREW,
};
