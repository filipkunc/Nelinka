//! Platform-independent authoring document, geometry and fixed-step simulation.
pub mod animation;
pub mod camera;
pub mod campaign;
pub mod creature_animation;
pub mod creature_ground;
pub mod document;
pub mod draw_order;
pub mod drawing;
pub mod editor;
pub mod geometry;
pub mod lighting;
pub mod objects;
pub mod presentation;
pub mod simulation;
pub mod sound_cues;
#[cfg(not(target_arch = "wasm32"))]
pub mod workspace;
