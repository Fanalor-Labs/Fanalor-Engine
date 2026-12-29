//! Stage 166: a model's mesh colliders on a headless server. Without a
//! renderer the models mesh colliders name load — their triangles and
//! materials, their images waiting — and only those; a renderer arriving
//! later uploads the images without touching the meshes. Every test but
//! the last needs no GPU; the last skips without an adapter unless
//! `FANALOR_REQUIRE_GPU=1` asks for one, as CI's lavapipe step does.
//!
//! `named.rs` is stage 174's: nodes named for collision land a ball
//! headless, and none of them is drawn.
//!
//! Acceptance 2, stage 149's convex crate landing headless, is
//! `physics3d.rs`'s `acceptance_7_a_model_with_convex_colliders_lands_on_a_floor`,
//! which no longer asks for an adapter.

mod bodiless;
mod colliding;
mod drawing;
mod models;
mod named;
