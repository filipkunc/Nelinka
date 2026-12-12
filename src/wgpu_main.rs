//! Native wgpu preview and isolated playtests; not yet the campaign/editor replacement.
#[cfg(not(target_arch = "wasm32"))]
mod pose_gpu;
#[cfg(not(target_arch = "wasm32"))]
#[path = "wgpu_backend/viewer.rs"]
mod viewer;
#[cfg(not(target_arch = "wasm32"))]
mod wgpu_backend;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    viewer::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    // The existing `nelinka` binary remains the browser entry point during migration.
    panic!("The wgpu preview currently requires a native target");
}
